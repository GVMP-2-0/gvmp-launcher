import { version } from "../../package.json";
import { voicePlugin } from "../../launcher.config.json";
import type { Backend, Unsubscribe } from "./backend";
import { canIgnoreAttention } from "./launcher";
import type {
  Action,
  Attention,
  ComponentId,
  ComponentState,
  Identity,
  InstallFailure,
  PlayOutcome,
  PlayStep,
  Progress,
  SessionEvent,
  SessionOutcome,
  Settings,
  UpdateStatus,
} from "./types";

type Listener<T> = (payload: T) => void;

const megabyte = 1024 * 1024;
const voiceTarget = (voicePlugin.channel === "beta" ? voicePlugin.beta ?? voicePlugin.stable : voicePlugin.stable).version;
const order: ComponentId[] = ["gta", "fivem", "teamspeak", "voice_plugin", "discord"];

const readyDetail: Record<ComponentId, string> = {
  gta: "D:\\SteamLibrary\\steamapps\\common\\Grand Theft Auto V",
  fivem: "C:\\Users\\Spieler\\AppData\\Local\\FiveM\\FiveM.exe",
  teamspeak: "C:\\Program Files\\TeamSpeak 3 Client",
  voice_plugin: "C:\\Users\\Spieler\\AppData\\Roaming\\TS3Client\\plugins\\GVMP-Voice_win64.dll",
  discord: "C:\\Users\\Spieler\\AppData\\Local\\Discord",
};

const downloadSize: Record<ComponentId, number> = {
  gta: 0,
  fivem: 5 * megabyte,
  teamspeak: 113 * megabyte,
  voice_plugin: 649176,
  discord: 160 * megabyte,
};

function ready(id: ComponentId): ComponentState {
  const state: ComponentState = { id, status: "ready", reason: null, detail: readyDetail[id], actions: [] };
  if (id === "voice_plugin") state.voice_version = { installed: voiceTarget, target: voiceTarget };
  return state;
}

function missing(id: ComponentId, actions: Action[] = ["install"]): ComponentState {
  return { id, status: "missing", reason: null, detail: null, actions };
}

function fresh(): Record<ComponentId, ComponentState> {
  return {
    gta: missing("gta", ["open_steam", "open_epic", "pick_folder"]),
    fivem: missing("fivem"),
    teamspeak: missing("teamspeak"),
    voice_plugin: { id: "voice_plugin", status: "blocked", reason: "needs_teamspeak", detail: null, actions: [] },
    discord: missing("discord"),
  };
}

function allReady(): Record<ComponentId, ComponentState> {
  return {
    gta: ready("gta"),
    fivem: ready("fivem"),
    teamspeak: ready("teamspeak"),
    voice_plugin: ready("voice_plugin"),
    discord: ready("discord"),
  };
}

const signedIn: Identity = {
  discord: { state: "signed_in", name: "Mara Lindner" },
  teamspeak: { state: "connected", uid: "AAAAAAAAAAAAAAAAAAAAAAAAAAA=" },
};

const noIdentity: Identity = { discord: { state: "unknown" }, teamspeak: { state: "unavailable" } };

interface Scenario {
  components: Record<ComponentId, ComponentState>;
  identity?: Identity;
  session?: SessionEvent[];
  sessionOutcome?: SessionOutcome;
  frozen?: Progress[];
  failures?: Partial<Record<ComponentId, InstallFailure>>;
  attention?: Attention;
  playStep?: PlayStep;
  update?: UpdateStatus;
  shortcutOffer?: boolean;
  shortcutFails?: boolean;
  closeFails?: boolean;
}

function scenario(name: string | null): Scenario {
  switch (name) {
    case "ready":
      return { components: allReady(), identity: signedIn };
    case "fivem-restart-required":
      return { components: allReady(), identity: signedIn, attention: "fivem_restart_required" };
    case "fivem-settings-failed":
      return { components: allReady(), identity: signedIn, attention: "fivem_settings_failed" };
    case "voice-update":
    case "voice-unknown": {
      const components = allReady();
      const unknown = name === "voice-unknown";
      components.voice_plugin = {
        ...ready("voice_plugin"),
        reason: unknown ? "voice_version_unknown" : "voice_update_available",
        voice_version: { installed: unknown ? null : "1.2.6-beta-8", target: voiceTarget },
        actions: ["install"],
      };
      return { components };
    }
    case "join-failed":
      return { components: allReady(), sessionOutcome: "still_rejected" };
    case "server-starting":
      return { components: allReady(), sessionOutcome: "server_starting" };
    case "server-info-failed":
      return { components: allReady(), identity: signedIn, sessionOutcome: "server_info_failed" };
    case "discord-close-failed":
      return { components: allReady(), sessionOutcome: "discord_missing", closeFails: true };
    case "rejoin":
      return {
        components: allReady(),
        identity: signedIn,
        session: [{ kind: "lost", reason: "restart", seconds: 10 }],
      };
    case "waiting":
      return {
        components: allReady(),
        identity: signedIn,
        session: [{ kind: "lost", reason: "restart", seconds: 10 }, { kind: "waiting_for_server" }],
      };
    case "blocked":
      return {
        components: allReady(),
        identity: signedIn,
        session: [{ kind: "lost", reason: "connection_lost", seconds: 10 }, { kind: "close_blocked" }],
      };
    case "rejoin-failed":
      return {
        components: allReady(),
        identity: signedIn,
        session: [{ kind: "lost", reason: "restart", seconds: 10 }, { kind: "starting" }],
        sessionOutcome: "other_error",
      };
    case "discord-help":
      return { components: allReady(), sessionOutcome: "discord_missing" };
    case "signed-out":
      return {
        components: allReady(),
        identity: { discord: { state: "signed_out" }, teamspeak: { state: "not_connected" } },
        attention: "discord_signed_out",
      };
    case "teamspeak-server":
      return { components: allReady(), identity: signedIn, attention: "teamspeak_not_connected" };
    case "progress":
      return {
        components: { ...fresh(), gta: ready("gta"), fivem: ready("fivem") },
        frozen: [
          { id: "teamspeak", phase: "downloading", received: 48 * megabyte, total: 113 * megabyte },
          { id: "discord", phase: "installing", received: 0, total: null },
        ],
      };
    case "problems":
      return {
        components: {
          gta: {
            id: "gta",
            status: "action_required",
            reason: "enhanced_only",
            detail: null,
            actions: ["open_steam", "pick_folder"],
          },
          fivem: { id: "fivem", status: "action_required", reason: "needs_first_run", detail: null, actions: ["first_run"] },
          teamspeak: missing("teamspeak"),
          voice_plugin: {
            id: "voice_plugin",
            status: "blocked",
            reason: "needs_teamspeak",
            detail: null,
            actions: [],
          },
          discord: ready("discord"),
        },
        failures: { teamspeak: { code: "publisher_mismatch", detail: "Unbekannt GmbH" } },
      };
    case "setup":
      return {
        components: {
          ...allReady(),
          fivem: { id: "fivem", status: "action_required", reason: "setup_running", detail: null, actions: [] },
        },
      };
    case "playing":
      return { components: allReady(), playStep: "voice" };
    case "attention":
      return { components: allReady(), attention: "voice_inactive" };
    case "discord":
      return { components: allReady(), attention: "discord_not_running" };
    case "update":
      return {
        components: allReady(),
        update: { phase: "downloading", received: 3.1 * megabyte, total: 5.2 * megabyte },
      };
    case "update-failed":
      return { components: allReady(), identity: signedIn, update: { phase: "failed" } };
    case "download-failed":
      return { components: allReady(), identity: signedIn, update: { phase: "download_failed" } };
    case "check-failed":
      return { components: allReady(), identity: signedIn, update: { phase: "check_failed" } };
    case "shortcut":
      return { components: allReady(), identity: signedIn, shortcutOffer: true };
    case "shortcut-failed":
      return { components: allReady(), identity: signedIn, shortcutOffer: true, shortcutFails: true };
    default:
      return { components: fresh() };
  }
}

function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

export function createMockBackend(name: string | null): Backend {
  const preset = scenario(name);
  const components = preset.components;
  const settings: Settings = { gta_path: null, close_on_play: false, auto_rejoin: false, shortcut_offered: false };
  const sessionListeners = new Set<Listener<SessionEvent>>();
  const endedListeners = new Set<Listener<SessionOutcome>>();
  const progressListeners = new Set<Listener<Progress>>();
  const stepListeners = new Set<Listener<PlayStep>>();
  const updateListeners = new Set<Listener<UpdateStatus>>();
  const cancelled = new Set<ComponentId>();
  const pendingFailures = { ...preset.failures };

  const listen = <T>(listeners: Set<Listener<T>>, handler: Listener<T>): Unsubscribe => {
    listeners.add(handler);
    return () => listeners.delete(handler);
  };
  const emit = <T>(listeners: Set<Listener<T>>, payload: T) => listeners.forEach((handler) => handler(payload));

  const unblockVoice = () => {
    if (components.teamspeak.status === "ready" && components.voice_plugin.status === "blocked") {
      components.voice_plugin = missing("voice_plugin");
    }
  };

  return {
    async getState() {
      const list = order.map((id) => ({ ...components[id] }));
      return { components: list, can_play: list.every((component) => component.status === "ready") };
    },

    async install(id) {
      const failure = pendingFailures[id];
      if (failure) {
        delete pendingFailures[id];
        await wait(300);
        throw failure;
      }
      if (preset.frozen?.some((progress) => progress.id === id)) {
        return new Promise<void>(() => undefined);
      }
      cancelled.delete(id);
      const total = downloadSize[id];
      for (let step = 0; step <= 20; step += 1) {
        if (cancelled.has(id)) {
          throw { code: "cancelled" } satisfies InstallFailure;
        }
        emit(progressListeners, { id, phase: "downloading", received: (total * step) / 20, total });
        await wait(90);
      }
      emit(progressListeners, { id, phase: "verifying", received: 0, total: null });
      await wait(500);
      emit(progressListeners, { id, phase: "installing", received: 0, total: null });
      await wait(1800);
      components[id] = ready(id);
      unblockVoice();
    },

    async cancelInstall(id) {
      cancelled.add(id);
    },

    async runAction(id, action) {
      await wait(200);
      if (action === "first_run") {
        components[id] = ready(id);
      }
    },

    async pickGtaFolder() {
      await wait(300);
      settings.gta_path = "E:\\Spiele\\Grand Theft Auto V";
      components.gta = { ...ready("gta"), detail: settings.gta_path };
      return "saved";
    },

    async clearGtaFolder() {
      settings.gta_path = null;
      return { ...settings };
    },

    async play(ignore): Promise<PlayOutcome> {
      if (preset.playStep) {
        emit(stepListeners, preset.playStep);
        return new Promise<PlayOutcome>(() => undefined);
      }
      for (const step of ["checking", "discord", "teamspeak", "voice"] satisfies PlayStep[]) {
        emit(stepListeners, step);
        await wait(450);
      }
      if (preset.attention && (!canIgnoreAttention(preset.attention) || !ignore.includes(preset.attention))) {
        return { kind: "attention", attention: preset.attention };
      }
      emit(stepListeners, "game");
      await wait(600);
      return { kind: "started" };
    },

    async openLink() {},

    async getSettings() {
      return { ...settings };
    },

    async setCloseOnPlay(value) {
      settings.close_on_play = value;
      return { ...settings };
    },

    async setAutoRejoin(value) {
      settings.auto_rejoin = value;
      return { ...settings };
    },

    async getIdentity() {
      return preset.identity ?? noIdentity;
    },

    async cancelSession() {},

    async closeGame() {
      await wait(1200);
      return !preset.closeFails;
    },

    async appVersion() {
      return version;
    },

    async minimize() {},
    async close() {},

    async startUpdateCheck() {
      window.setTimeout(() => {
        preset.frozen?.forEach((progress) => emit(progressListeners, progress));
        if (preset.update) {
          emit(updateListeners, preset.update);
        }
        preset.session?.forEach((event) => emit(sessionListeners, event));
        if (preset.sessionOutcome) {
          emit(endedListeners, preset.sessionOutcome);
        }
      }, 400);
    },

    async shortcutOffer() {
      await wait(600);
      return Boolean(preset.shortcutOffer) && !settings.shortcut_offered;
    },

    async createDesktopShortcut() {
      settings.shortcut_offered = true;
      await wait(500);
      if (preset.shortcutFails) {
        throw new Error("access denied");
      }
    },

    async dismissShortcutOffer() {
      settings.shortcut_offered = true;
    },

    onInstallProgress: (handler) => listen(progressListeners, handler),
    onPlayStep: (handler) => listen(stepListeners, handler),
    onUpdateStatus: (handler) => listen(updateListeners, handler),
    onSessionEvent: (handler) => listen(sessionListeners, handler),
    onSessionEnded: (handler) => listen(endedListeners, handler),
  };
}
