import { useCallback, useEffect, useRef, useState } from "react";

import type { Backend } from "../lib/backend";
import { connectionFailure, diagnosticText } from "../lib/launcher";
import { actionFailed, pickNotice, type Activity, type SessionStage } from "../lib/texts";
import type {
  Action,
  Attention,
  ComponentId,
  Identity,
  InstallFailure,
  LauncherState,
  LossReason,
  PlayStep,
  SessionOutcome,
  Settings,
  UpdateStatus,
} from "../lib/types";

const POLL_MS = 4000;
const FAST_POLL_MS = 1500;
const FINISHING_MS: Record<ComponentId, number> = {
  gta: 0,
  fivem: 15000,
  teamspeak: 6000,
  voice_plugin: 6000,
  discord: 30000,
};
const STARTED_NOTE_MS = 12000;

type PerComponent<T> = Partial<Record<ComponentId, T>>;

export interface PlayState {
  running: boolean;
  step: PlayStep | null;
  attention: Attention | null;
  failed: boolean;
  started: boolean;
}

const idlePlay: PlayState = { running: false, step: null, attention: null, failed: false, started: false };

export type SessionState =
  | { stage: SessionStage; reason: LossReason; until: number | null }
  | { stage: "failed"; message: string };

export type DiscordHelp = "closed" | "open" | "restarting" | "close_failed";

export type ShortcutOffer = "closed" | "open" | "working" | "failed";

export type ShortcutResult = "created" | "failed";

function without<T>(record: PerComponent<T>, id: ComponentId): PerComponent<T> {
  const copy = { ...record };
  delete copy[id];
  return copy;
}

function toFailure(error: unknown): InstallFailure {
  if (typeof error === "object" && error !== null && "code" in error) {
    return error as InstallFailure;
  }
  return { code: "installer_failed" };
}

export function useLauncher(backend: Backend) {
  const [launcher, setLauncher] = useState<LauncherState | null>(null);
  const [activities, setActivities] = useState<PerComponent<Activity>>({});
  const [failures, setFailures] = useState<PerComponent<InstallFailure>>({});
  const [notices, setNotices] = useState<PerComponent<string>>({});
  const [play, setPlay] = useState<PlayState>(idlePlay);
  const [update, setUpdate] = useState<UpdateStatus | null>(null);
  const [settings, setSettings] = useState<Settings>({
    gta_path: null,
    close_on_play: false,
    auto_rejoin: false,
    shortcut_offered: false,
  });
  const [version, setVersion] = useState("");
  const [settingsFailed, setSettingsFailed] = useState(false);
  const [identity, setIdentity] = useState<Identity | null>(null);
  const [session, setSession] = useState<SessionState | null>(null);
  const [lastOutcome, setLastOutcome] = useState<SessionOutcome | null>(null);
  const [discordHelp, setDiscordHelp] = useState<DiscordHelp>("closed");
  const [shortcutOffer, setShortcutOffer] = useState<ShortcutOffer>("closed");
  const [shortcutResult, setShortcutResult] = useState<ShortcutResult | null>(null);
  const ignored = useRef<Attention[]>([]);
  const finishing = useRef<PerComponent<number>>({});

  const refresh = useCallback(async () => {
    void backend
      .getIdentity()
      .then(setIdentity)
      .catch(() => undefined);
    try {
      const next = await backend.getState();
      setLauncher(next);
      const now = Date.now();
      for (const component of next.components) {
        const until = finishing.current[component.id];
        if (until !== undefined && (component.status === "ready" || now > until)) {
          delete finishing.current[component.id];
          setActivities((current) =>
            current[component.id]?.phase === "finishing" ? without(current, component.id) : current,
          );
        }
      }
    } catch {
      return;
    }
  }, [backend]);

  useEffect(() => {
    void refresh();
    void backend.getSettings().then(setSettings).catch(() => undefined);
    void backend.appVersion().then(setVersion).catch(() => undefined);
    const unsubscribe = [
      backend.onInstallProgress((progress) =>
        setActivities((current) => ({
          ...current,
          [progress.id]: { phase: progress.phase, received: progress.received, total: progress.total },
        })),
      ),
      backend.onPlayStep((step) => setPlay((current) => (current.running ? { ...current, step } : current))),
      backend.onUpdateStatus(setUpdate),
      backend.onSessionEvent((event) => {
        if (event.kind === "connected") {
          setLastOutcome("connected");
          setSession(null);
        } else if (event.kind === "lost") {
          setSession({ stage: "lost", reason: event.reason, until: Date.now() + event.seconds * 1000 });
        } else {
          setSession((current) =>
            current && current.stage !== "failed" ? { ...current, stage: event.kind, until: null } : current,
          );
        }
      }),
      backend.onSessionEnded((outcome) => {
        setLastOutcome(outcome);
        const message = connectionFailure(outcome);
        if (message || outcome === "discord_missing") setPlay(idlePlay);
        if (outcome === "discord_missing") {
          setSession(null);
          setDiscordHelp("open");
          return;
        }
        setSession(message ? { stage: "failed", message } : null);
      }),
    ];
    void backend.startUpdateCheck().catch(() => setUpdate({ phase: "check_failed" }));
    let mounted = true;
    void backend
      .shortcutOffer()
      .then((offer) => {
        if (mounted && offer) {
          setShortcutOffer("open");
        }
      })
      .catch(() => undefined);
    const onFocus = () => void refresh();
    window.addEventListener("focus", onFocus);
    return () => {
      mounted = false;
      unsubscribe.forEach((stop) => stop());
      window.removeEventListener("focus", onFocus);
    };
  }, [backend, refresh]);

  const ready = launcher !== null;
  useEffect(() => {
    if (ready) void backend.launcherReady().catch(() => undefined);
  }, [backend, ready]);

  const busy = Object.keys(activities).length > 0;
  useEffect(() => {
    const timer = window.setInterval(
      () => {
        if (!document.hidden) {
          void refresh();
        }
      },
      busy ? FAST_POLL_MS : POLL_MS,
    );
    return () => window.clearInterval(timer);
  }, [busy, refresh]);

  useEffect(() => {
    if (!play.started) {
      return;
    }
    const timer = window.setTimeout(() => setPlay(idlePlay), STARTED_NOTE_MS);
    return () => window.clearTimeout(timer);
  }, [play.started]);

  const install = useCallback(
    async (id: ComponentId) => {
      setFailures((current) => without(current, id));
      setNotices((current) => without(current, id));
      setActivities((current) => ({ ...current, [id]: { phase: "preparing", received: 0, total: null } }));
      try {
        await backend.install(id);
        finishing.current[id] = Date.now() + FINISHING_MS[id];
        setActivities((current) => ({ ...current, [id]: { phase: "finishing", received: 0, total: null } }));
      } catch (error) {
        const failure = toFailure(error);
        setActivities((current) => without(current, id));
        if (failure.code !== "cancelled") {
          setFailures((current) => ({ ...current, [id]: failure }));
        }
      }
      await refresh();
    },
    [backend, refresh],
  );

  const cancelInstall = useCallback((id: ComponentId) => void backend.cancelInstall(id), [backend]);

  const runAction = useCallback(
    async (id: ComponentId, action: Action) => {
      if (action === "install") {
        await install(id);
        return;
      }
      setNotices((current) => without(current, id));
      setFailures((current) => without(current, id));
      try {
        if (action === "pick_folder") {
          const notice = pickNotice(await backend.pickGtaFolder());
          if (notice) {
            setNotices((current) => ({ ...current, [id]: notice }));
          }
          setSettings(await backend.getSettings());
        } else {
          await backend.runAction(id, action);
        }
      } catch {
        setNotices((current) => ({ ...current, [id]: actionFailed }));
      }
      await refresh();
    },
    [backend, install, refresh],
  );

  const startPlay = useCallback(
    async (ignore?: Attention) => {
      if (ignore && !ignored.current.includes(ignore)) {
        ignored.current = [...ignored.current, ignore];
      }
      setPlay({ ...idlePlay, running: true, step: "checking" });
      setLastOutcome(null);
      try {
        const outcome = await backend.play(ignored.current);
        if (outcome.kind === "started") {
          ignored.current = [];
          setPlay({ ...idlePlay, started: true });
        } else if (outcome.kind === "attention") {
          setPlay({ ...idlePlay, attention: outcome.attention });
        } else {
          ignored.current = [];
          setPlay(idlePlay);
          await refresh();
        }
      } catch {
        ignored.current = [];
        setLastOutcome("start_failed");
        setPlay({ ...idlePlay, failed: true });
      }
    },
    [backend, refresh],
  );

  const cancelPlay = useCallback(() => {
    ignored.current = [];
    setPlay(idlePlay);
  }, []);

  const saveSettings = useCallback(async (pending: Promise<Settings>) => {
    try {
      setSettings(await pending);
      setSettingsFailed(false);
    } catch {
      setSettingsFailed(true);
    }
  }, []);

  const cancelSession = useCallback(() => {
    setSession(null);
    void backend.cancelSession();
  }, [backend]);

  const dismissSession = useCallback(() => setSession(null), []);

  const closeDiscordHelp = useCallback(() => setDiscordHelp("closed"), []);

  const restartGame = useCallback(async () => {
    setDiscordHelp("restarting");
    const closed = await backend.closeGame().catch(() => false);
    if (!closed) {
      setDiscordHelp("close_failed");
      return;
    }
    setDiscordHelp("closed");
    await startPlay();
  }, [backend, startPlay]);

  const createShortcut = useCallback(async () => {
    setShortcutResult(null);
    try {
      await backend.createDesktopShortcut();
      setShortcutResult("created");
      return true;
    } catch {
      setShortcutResult("failed");
      return false;
    }
  }, [backend]);

  const acceptShortcutOffer = useCallback(async () => {
    setShortcutOffer("working");
    setShortcutOffer((await createShortcut()) ? "closed" : "failed");
  }, [createShortcut]);

  const closeShortcutOffer = useCallback(() => {
    setShortcutOffer("closed");
    void backend.dismissShortcutOffer().catch(() => undefined);
  }, [backend]);

  const clearGtaFolder = useCallback(async () => {
    await saveSettings(backend.clearGtaFolder());
    await refresh();
  }, [backend, refresh, saveSettings]);

  return {
    launcher,
    activities,
    failures,
    notices,
    play,
    update,
    settings,
    version,
    busy,
    diagnostics: diagnosticText({ version, launcher, settings, update, outcome: lastOutcome, failures }),
    identity,
    session,
    discordHelp,
    shortcutOffer,
    shortcutResult,
    runAction,
    cancelInstall,
    startPlay,
    cancelPlay,
    settingsFailed,
    setCloseOnPlay: (value: boolean) => saveSettings(backend.setCloseOnPlay(value)),
    setAutoRejoin: (value: boolean) => saveSettings(backend.setAutoRejoin(value)),
    cancelSession,
    dismissSession,
    closeDiscordHelp,
    restartGame,
    clearGtaFolder,
    createShortcut,
    acceptShortcutOffer,
    closeShortcutOffer,
  };
}

export type Launcher = ReturnType<typeof useLauncher>;
