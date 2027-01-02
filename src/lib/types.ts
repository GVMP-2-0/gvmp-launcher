export type ComponentId = "gta" | "fivem" | "teamspeak" | "voice_plugin" | "discord";

export type Status = "ready" | "missing" | "action_required" | "blocked";

export type Reason =
  | "enhanced_only"
  | "needs_first_run"
  | "setup_running"
  | "needs_64_bit"
  | "needs_teamspeak"
  | "voice_update_available"
  | "voice_version_unknown";

export type Action =
  | "install"
  | "first_run"
  | "pick_folder"
  | "open_steam"
  | "open_epic"
  | "open_rockstar";

export interface ComponentState {
  id: ComponentId;
  status: Status;
  reason: Reason | null;
  detail: string | null;
  actions: Action[];
  voice_version?: { installed: string | null; target: string } | null;
}

export interface LauncherState {
  components: ComponentState[];
  can_play: boolean;
}

export interface Settings {
  gta_path: string | null;
  close_on_play: boolean;
  auto_rejoin: boolean;
  shortcut_offered: boolean;
}

export type DiscordAccount = { state: "signed_in"; name: string } | { state: "signed_out" } | { state: "unknown" };

export type TeamspeakLink = { state: "connected"; uid: string } | { state: "not_connected" } | { state: "unavailable" };

export interface Identity {
  discord: DiscordAccount;
  teamspeak: TeamspeakLink;
}

export type LossReason = "restart" | "connection_lost";

export type SessionEvent =
  | { kind: "connected" }
  | { kind: "lost"; reason: LossReason; seconds: number }
  | { kind: "closing" }
  | { kind: "close_blocked" }
  | { kind: "waiting_for_server" }
  | { kind: "starting" };

export type SessionOutcome =
  | "connected"
  | "still_rejected"
  | "server_starting"
  | "server_info_failed"
  | "other_error"
  | "start_failed"
  | "timed_out"
  | "stopped"
  | "discord_missing"
  | "game_closed"
  | "kicked"
  | "close_blocked"
  | "server_unreachable"
  | "gave_up";

export type Phase = "preparing" | "downloading" | "verifying" | "installing";

export interface Progress {
  id: ComponentId;
  phase: Phase;
  received: number;
  total: number | null;
}

export type InstallErrorCode =
  | "not_installable"
  | "cancelled"
  | "host_not_allowed"
  | "download_failed"
  | "signature_invalid"
  | "publisher_mismatch"
  | "checksum_mismatch"
  | "version_lookup_failed"
  | "teamspeak_missing"
  | "package_installer_missing"
  | "installer_cancelled"
  | "installer_failed";

export interface InstallFailure {
  code: InstallErrorCode;
  detail?: string;
}

export type Attention =
  | "fivem_restart_required"
  | "fivem_settings_failed"
  | "discord_not_running"
  | "discord_signed_out"
  | "voice_inactive"
  | "teamspeak_not_connected";

export type PlayStep = "checking" | "discord" | "teamspeak" | "voice" | "teamspeak_server" | "server" | "game";

export type PlayOutcome =
  | { kind: "started" }
  | { kind: "not_ready"; missing: ComponentId[] }
  | { kind: "attention"; attention: Attention };

export type PickResult = "saved" | "cancelled" | "enhanced_only" | "not_gta";

export type LinkKey = "website" | "discord" | "help" | "ticket" | "connections" | "download";

export type UpdateStatus =
  | { phase: "available"; version: string }
  | { phase: "downloading"; received: number; total: number | null }
  | { phase: "installing" }
  | { phase: "check_failed" }
  | { phase: "download_failed" }
  | { phase: "failed" };
