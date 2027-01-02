import type {
  Attention,
  ComponentId,
  InstallFailure,
  LauncherState,
  SessionOutcome,
  Settings,
  UpdateStatus,
} from "./types";

const connectionFailures: Partial<Record<SessionOutcome, string>> = {
  server_starting: "Der GVMP-Server startet gerade. Lass FiveM geöffnet und versuche es in ein paar Minuten erneut.",
  server_info_failed: "FiveM konnte die Serverdaten nicht laden. Prüfe deine Internetverbindung und versuche es erneut.",
  still_rejected: "FiveM konnte die Anmeldung auch nach mehreren Versuchen nicht bestätigen. Starte FiveM neu und versuche es noch einmal.",
  other_error: "Die Verbindung wurde abgelehnt oder unterbrochen. Prüfe die Meldung in FiveM, bevor du es erneut versuchst.",
  start_failed: "FiveM konnte nicht gestartet werden. Prüfe die Installation und versuche es erneut.",
  timed_out: "Der Launcher konnte die Verbindung nicht bestätigen. Prüfe in FiveM, ob du bereits verbunden bist.",
  close_blocked: "FiveM läuft noch. Schließe es selbst und klicke dann auf „Spielen“.",
  server_unreachable: "Der Server ist weiterhin nicht erreichbar. Versuche es später erneut.",
  gave_up: "Die Verbindung ist mehrmals hintereinander abgebrochen. Der Launcher versucht es nicht weiter. Prüfe deine Verbindung und starte FiveM erneut.",
};

export function connectionFailure(outcome: SessionOutcome): string | null {
  return connectionFailures[outcome] ?? null;
}

export function canIgnoreAttention(attention: Attention): boolean {
  return attention !== "fivem_restart_required" && attention !== "fivem_settings_failed";
}

export function isUpdating(update: UpdateStatus | null): boolean {
  return update?.phase === "available" || update?.phase === "downloading" || update?.phase === "installing";
}

interface DiagnosticState {
  version: string;
  launcher: LauncherState | null;
  settings: Settings;
  update: UpdateStatus | null;
  outcome: SessionOutcome | null;
  failures: Partial<Record<ComponentId, InstallFailure>>;
}

export function diagnosticText({ version, launcher, settings, update, outcome, failures }: DiagnosticState): string {
  const lines = [
    `GVMP Launcher ${version || "?"}`,
    `close_on_play=${settings.close_on_play} auto_rejoin=${settings.auto_rejoin}`,
    `update=${update?.phase ?? "-"} session=${outcome ?? "-"}`,
  ];
  for (const component of launcher?.components ?? []) {
    const { id, status, reason, voice_version } = component;
    const fields: string[] = [id, status];
    if (reason) fields.push(reason);
    if (voice_version) fields.push(`installed=${voice_version.installed ?? "?"}`, `target=${voice_version.target}`);
    const failure = failures[id];
    if (failure) fields.push(`error=${failure.code}`);
    lines.push(fields.join(" "));
  }
  return lines.join("\n");
}
