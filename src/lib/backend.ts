import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  Action,
  Attention,
  ComponentId,
  Identity,
  LauncherState,
  LinkKey,
  PickResult,
  PlayOutcome,
  PlayStep,
  Progress,
  SessionEvent,
  SessionOutcome,
  Settings,
  UpdateStatus,
} from "./types";

export type Unsubscribe = () => void;

export interface Backend {
  getState(): Promise<LauncherState>;
  install(id: ComponentId): Promise<void>;
  cancelInstall(id: ComponentId): Promise<void>;
  runAction(id: ComponentId, action: Action): Promise<void>;
  pickGtaFolder(): Promise<PickResult>;
  clearGtaFolder(): Promise<Settings>;
  play(ignore: Attention[]): Promise<PlayOutcome>;
  openLink(key: LinkKey): Promise<void>;
  getSettings(): Promise<Settings>;
  setCloseOnPlay(value: boolean): Promise<Settings>;
  setAutoRejoin(value: boolean): Promise<Settings>;
  getIdentity(): Promise<Identity>;
  cancelSession(): Promise<void>;
  closeGame(): Promise<boolean>;
  appVersion(): Promise<string>;
  minimize(): Promise<void>;
  close(): Promise<void>;
  startUpdateCheck(): Promise<void>;
  launcherReady(): Promise<void>;
  shortcutOffer(): Promise<boolean>;
  createDesktopShortcut(): Promise<void>;
  dismissShortcutOffer(): Promise<void>;
  onInstallProgress(handler: (progress: Progress) => void): Unsubscribe;
  onPlayStep(handler: (step: PlayStep) => void): Unsubscribe;
  onUpdateStatus(handler: (status: UpdateStatus) => void): Unsubscribe;
  onSessionEvent(handler: (event: SessionEvent) => void): Unsubscribe;
  onSessionEnded(handler: (outcome: SessionOutcome) => void): Unsubscribe;
}

function subscribe<T>(event: string, handler: (payload: T) => void): Unsubscribe {
  let active = true;
  let unlisten: UnlistenFn | undefined;
  void listen<T>(event, (message) => handler(message.payload)).then((stop) => {
    if (active) {
      unlisten = stop;
    } else {
      stop();
    }
  });
  return () => {
    active = false;
    unlisten?.();
  };
}

function createTauriBackend(): Backend {
  let updateListener: Promise<UnlistenFn> | undefined;
  return {
    getState: () => invoke("get_state"),
    install: (id) => invoke("install", { id }),
    cancelInstall: (id) => invoke("cancel_install", { id }),
    runAction: (id, action) => invoke("run_action", { id, action }),
    pickGtaFolder: () => invoke("pick_gta_folder"),
    clearGtaFolder: () => invoke("clear_gta_folder"),
    play: (ignore) => invoke("play", { ignore }),
    openLink: (key) => invoke("open_link", { key }),
    getSettings: () => invoke("get_settings"),
    setCloseOnPlay: (value) => invoke("set_close_on_play", { value }),
    setAutoRejoin: (value) => invoke("set_auto_rejoin", { value }),
    getIdentity: () => invoke("get_identity"),
    cancelSession: () => invoke("cancel_session"),
    closeGame: () => invoke("close_game"),
    appVersion: () => invoke("app_version"),
    minimize: () => invoke("minimize_window"),
    close: () => invoke("close_window"),
    launcherReady: () => invoke("launcher_ready"),
    startUpdateCheck: async () => {
      await updateListener;
      return invoke("start_update_check");
    },
    shortcutOffer: () => invoke("shortcut_offer"),
    createDesktopShortcut: () => invoke("create_desktop_shortcut"),
    dismissShortcutOffer: () => invoke("dismiss_shortcut_offer"),
    onInstallProgress: (handler) => subscribe("install-progress", handler),
    onPlayStep: (handler) => subscribe("play-step", handler),
    onUpdateStatus: (handler) => {
      const subscription = listen<UpdateStatus>("update-status", ({ payload }) => handler(payload));
      updateListener = subscription;
      return () => void subscription.then((stop) => stop()).catch(() => undefined);
    },
    onSessionEvent: (handler) => subscribe("session-event", handler),
    onSessionEnded: (handler) => subscribe("session-ended", handler),
  };
}

export const isTauri = "__TAURI_INTERNALS__" in window;

export async function loadBackend(): Promise<Backend> {
  if (isTauri) {
    return createTauriBackend();
  }
  if (!import.meta.env.DEV) {
    throw new Error("The launcher requires the Tauri runtime.");
  }
  const { createMockBackend } = await import("./mock-backend");
  return createMockBackend(new URLSearchParams(window.location.search).get("scenario"));
}
