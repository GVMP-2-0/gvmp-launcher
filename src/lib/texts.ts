import type {
  Action,
  Attention,
  ComponentId,
  ComponentState,
  InstallFailure,
  LinkKey,
  LossReason,
  Phase,
  PickResult,
  PlayStep,
  UpdateStatus,
} from "./types";
import { formatMegabytes } from "./format";

export type LocalPhase = Phase | "finishing";

export interface Activity {
  phase: LocalPhase;
  received: number;
  total: number | null;
}

export const componentNames: Record<ComponentId, string> = {
  gta: "GTA V Legacy",
  fivem: "FiveM",
  teamspeak: "TeamSpeak 3",
  voice_plugin: "GVMP-Voice",
  discord: "Discord",
};

export const componentPurpose: Record<ComponentId, string> = {
  gta: "Das Grundspiel in der Legacy-Version.",
  fivem: "Darüber verbindest du dich mit GVMP.",
  teamspeak: "Unser Sprachchat läuft über TeamSpeak 3.",
  voice_plugin: "Verbindet TeamSpeak mit dem Spiel.",
  discord: "Dein Discord-Konto weist dich beim Verbinden aus.",
};

export function statusText(state: ComponentState): string {
  if (state.status === "ready") {
    if (state.voice_version) {
      return state.voice_version.installed ? `Version ${state.voice_version.installed}` : "Version unbekannt";
    }
    return "Bereit";
  }
  switch (state.reason) {
    case "enhanced_only":
      return "Du hast nur GTA V Enhanced installiert. Installiere zusätzlich GTA V Legacy – die Version ist in deinem Kauf enthalten.";
    case "needs_first_run":
      return "FiveM ist noch nicht fertig eingerichtet. Starte es einmal und warte, bis das Hauptmenü erscheint.";
    case "setup_running":
      return "FiveM richtet sich gerade ein. Warte, bis das Hauptmenü erscheint – dann geht es hier von selbst weiter.";
    case "needs_64_bit":
      return "Du hast TeamSpeak 3 in 32 Bit. Für GVMP-Voice brauchst du die 64-Bit-Version.";
    case "needs_teamspeak":
      return "Installiere zuerst TeamSpeak 3.";
    default:
      break;
  }
  if (state.id === "gta") {
    return "Nicht gefunden. Installiere es über deinen Store oder wähle den Ordner selbst.";
  }
  if (state.voice_version) {
    return `Version ${state.voice_version.target} ist für dich verfügbar.`;
  }
  return "Noch nicht installiert.";
}

export function actionLabel(id: ComponentId, action: Action, state: ComponentState): string {
  switch (action) {
    case "install":
      if (state.reason === "voice_update_available") return "Aktualisieren";
      if (state.reason === "voice_version_unknown") return "Neu installieren";
      return id === "teamspeak" && state.reason === "needs_64_bit" ? "64 Bit installieren" : "Installieren";
    case "first_run":
      return "FiveM einrichten";
    case "pick_folder":
      return "Ordner wählen";
    case "open_steam":
      return "Steam";
    case "open_epic":
      return "Epic Games";
    case "open_rockstar":
      return "Rockstar";
  }
}

export function activityText(id: ComponentId, activity: Activity): string {
  switch (activity.phase) {
    case "preparing":
      return "Wird vorbereitet …";
    case "downloading": {
      if (!activity.total) {
        return activity.received > 0
          ? `Wird geladen … ${formatMegabytes(activity.received)} MB`
          : "Wird geladen …";
      }
      const percent = Math.floor((activity.received / activity.total) * 100);
      return `Wird geladen … ${percent} % · ${formatMegabytes(activity.received)} von ${formatMegabytes(activity.total)} MB`;
    }
    case "verifying":
      return "Datei wird geprüft …";
    case "installing":
      return id === "voice_plugin"
        ? "TeamSpeak fragt, ob das Plugin installiert werden soll. Bestätige dort mit „Installieren“."
        : "Das Installationsfenster ist offen. Folge dort den Schritten.";
    case "finishing":
      return "Installation wird abgeschlossen …";
  }
}

export function failureText(failure: InstallFailure): string {
  switch (failure.code) {
    case "installer_cancelled":
      return "Du hast die Installation abgebrochen.";
    case "host_not_allowed":
      return "Der Download wurde gestoppt, weil er auf eine unbekannte Adresse umgeleitet wurde.";
    case "download_failed":
      return "Der Download ist fehlgeschlagen. Prüfe deine Internetverbindung und versuche es erneut.";
    case "signature_invalid":
      return "Die geladene Datei hat keine gültige Signatur und wurde deshalb nicht gestartet.";
    case "publisher_mismatch":
      return `Die geladene Datei stammt von einem unerwarteten Herausgeber${failure.detail ? ` (${failure.detail})` : ""} und wurde deshalb nicht gestartet.`;
    case "checksum_mismatch":
      return "Die geladene Datei ist beschädigt oder wurde verändert und wurde deshalb nicht gestartet.";
    case "version_lookup_failed":
      return "Die freigegebene Plugin-Version konnte nicht bestätigt werden. Prüfe, ob ein Launcher-Update verfügbar ist.";
    case "teamspeak_missing":
      return "TeamSpeak 3 wurde nicht gefunden. Installiere es zuerst.";
    case "package_installer_missing":
      return "Der Paket-Installer von TeamSpeak fehlt. Installiere TeamSpeak 3 in der 64-Bit-Version erneut.";
    case "installer_failed":
      return "Die Installation ist fehlgeschlagen. Prüfe die Meldung im Installationsfenster und versuche es erneut.";
    case "not_installable":
    case "cancelled":
      return "Die Installation wurde nicht ausgeführt.";
  }
}

export function pickNotice(result: PickResult): string | null {
  switch (result) {
    case "not_gta":
      return "In diesem Ordner liegt kein GTA V. Wähle den Ordner, in dem die Datei GTA5.exe liegt.";
    case "enhanced_only":
      return "Das ist GTA V Enhanced. Wähle den Ordner von GTA V Legacy.";
    default:
      return null;
  }
}

export const actionFailed = "Das hat nicht geklappt. Versuche es erneut.";

export const playStepText: Record<PlayStep, string> = {
  checking: "Alles wird geprüft …",
  discord: "Discord wird gestartet …",
  teamspeak: "TeamSpeak wird gestartet …",
  voice: "Warte auf das Voice-Plugin …",
  teamspeak_server: "TeamSpeak verbindet sich mit GVMP …",
  server: "Verbindung zum Server wird vorbereitet …",
  game: "FiveM wird gestartet …",
};

export const playTexts = {
  button: "Spielen",
  buttonHint: "Mit GVMP verbinden",
  started: "FiveM startet. Viel Spaß auf GVMP!",
  failed: "FiveM konnte nicht gestartet werden. Versuche es erneut.",
  updating: "Der Launcher wird gerade aktualisiert.",
  installing: "Warte, bis die Installation abgeschlossen ist.",
  allReady: "Alles bereit. Du kannst loslegen.",
  open: (count: number) => (count === 1 ? "Noch 1 Schritt offen" : `Noch ${count} Schritte offen`),
  progress: (ready: number, total: number) => `${ready} von ${total} bereit`,
};

export interface AttentionText {
  title: string;
  body: string;
  steps: string[];
  retry: string;
}

export const attentionTexts: Record<Attention, AttentionText> = {
  fivem_restart_required: {
    title: "FiveM muss neu gestartet werden",
    body: "FiveM läuft bereits mit anderen Einstellungen. Die Einstellungen für GVMP werden erst beim nächsten Start wirksam.",
    steps: [
      "Beende FiveM über das Spielmenü und warte, bis es vollständig geschlossen ist.",
      "Klicke auf „Erneut prüfen“. Der Launcher übernimmt die Einstellungen und startet FiveM.",
    ],
    retry: "Erneut prüfen",
  },
  fivem_settings_failed: {
    title: "FiveM-Einstellungen nicht verfügbar",
    body: "Der Launcher konnte die Datei FiveM.app\\CitizenFX.ini nicht prüfen oder sicher aktualisieren.",
    steps: [
      "Schließe FiveM und alle Programme, die die Datei geöffnet haben.",
      "Prüfe deine Schreibrechte für den Ordner FiveM.app und den Schreibschutz der Datei.",
    ],
    retry: "Erneut prüfen",
  },
  voice_inactive: {
    title: "Das Voice-Plugin antwortet nicht",
    body: "TeamSpeak läuft, aber GVMP-Voice ist dort nicht aktiv. Ohne das Plugin hört dich im Spiel niemand.",
    steps: [
      "Öffne in TeamSpeak „Extras“ → „Optionen“ → „Addons“.",
      "Aktiviere dort „GVMP-Voice“.",
      "Starte TeamSpeak neu, falls das Plugin in der Liste fehlt.",
    ],
    retry: "Erneut prüfen",
  },
  discord_not_running: {
    title: "Discord ist nicht gestartet",
    body: "Discord hat sich nicht rechtzeitig gemeldet. Ohne laufendes Discord lässt dich der Server nicht rein.",
    steps: ["Starte Discord und melde dich an.", "Klicke danach auf „Erneut versuchen“."],
    retry: "Erneut versuchen",
  },
  discord_signed_out: {
    title: "Du bist in Discord nicht angemeldet",
    body: "Discord läuft, aber es ist kein Konto angemeldet. Ohne dein Discord-Konto lässt dich der Server nicht rein.",
    steps: ["Öffne Discord und melde dich an.", "Klicke danach auf „Erneut prüfen“."],
    retry: "Erneut prüfen",
  },
  teamspeak_not_connected: {
    title: "Du bist nicht auf dem GVMP-TeamSpeak",
    body: "TeamSpeak läuft, ist aber nicht mit unserem TeamSpeak verbunden. Ohne die Verbindung hört dich im Spiel niemand.",
    steps: [
      "Öffne TeamSpeak und bestätige die Abfrage, falls es fragt, ob es die Verbindung wechseln soll.",
      "Verbinde dich sonst selbst mit voice.gvmp.de.",
      "Klicke danach auf „Erneut prüfen“.",
    ],
    retry: "Erneut prüfen",
  },
};

export type SessionStage = "lost" | "closing" | "close_blocked" | "waiting_for_server" | "starting";

export const sessionTexts = {
  title: {
    restart: "Der Server startet neu",
    connection_lost: "Die Verbindung zum Server ist abgebrochen",
  } satisfies Record<LossReason, string>,
  lost: (seconds: number) =>
    seconds === 1
      ? "Damit du wieder reinkommst, muss FiveM einmal neu starten. Der Launcher schließt es in 1 Sekunde und verbindet dich neu."
      : `Damit du wieder reinkommst, muss FiveM einmal neu starten. Der Launcher schließt es in ${seconds} Sekunden und verbindet dich neu.`,
  closing: "FiveM wird geschlossen …",
  close_blocked: "FiveM lässt sich nicht schließen. Schließe es bitte selbst – danach geht es hier von allein weiter.",
  waiting_for_server: "Warte, bis der Server wieder erreichbar ist. Du musst nichts tun.",
  starting: "Der Launcher bereitet die Verbindung zu FiveM vor …",
  failedTitle: "Verbindung fehlgeschlagen",
  cancel: "Nicht neu verbinden",
};

export const discordHelpTexts = {
  title: "FiveM hat dein Discord-Konto nicht erkannt",
  body: "Der Server lässt dich nur mit deinem Discord-Konto rein. FiveM fragt Discord danach – aber nur ein einziges Mal beim Start.",
  steps: [
    "Öffne Discord und prüfe, ob du angemeldet bist.",
    "Bestätige dort die Anfrage von FiveM, falls eine angezeigt wird.",
    "Klicke danach hier auf „FiveM neu starten“.",
  ],
  restart: "FiveM neu starten",
  restarting: "FiveM wird neu gestartet …",
  closeFailed: "FiveM konnte nicht beendet werden. Schließe FiveM selbst und versuche es noch einmal.",
};

export const identityTexts = {
  discordSignedIn: "Angemeldet als",
  discordSignedOut: "Nicht angemeldet. Öffne Discord und melde dich an.",
  teamspeakConnected: "Mit dem GVMP-TeamSpeak verbunden",
  teamspeakId: "Deine ID",
  copy: "Kopieren",
  copied: "Kopiert",
  linkHint: "Öffnet dein Profil auf gvmp.de. Dort trägst du die TeamSpeak-ID unter „Verbindungen“ ein.",
};

export const dialogTexts = {
  connectAnyway: "Trotzdem verbinden",
  cancel: "Abbrechen",
  close: "Schließen",
};

export const cardTexts = {
  cancel: "Abbrechen",
  retry: "Erneut versuchen",
  storePrefix: "Installieren über",
};

export const headerTexts = {
  title: "Was du zum Spielen brauchst",
  subtitle: "Der Launcher prüft alles und hilft dir beim Installieren.",
};

export const linkLabels: Record<LinkKey, string> = {
  website: "Website",
  discord: "Discord",
  help: "Hilfe",
  ticket: "Ticket",
  connections: "Im UCP verknüpfen",
  download: "Neue Version laden",
};

export const settingsTexts = {
  title: "Einstellungen",
  saveFailed: "Die Änderung konnte nicht gespeichert werden. Prüfe, ob du in deinem Benutzerordner Dateien speichern kannst.",
  closeOnPlay: "Launcher nach dem Spielstart schließen",
  closeOnPlayHint: "Sonst bleibt er minimiert in der Taskleiste.",
  autoRejoin: "Automatisch neu verbinden",
  autoRejoinHint: "Bei Server-Neustart oder Verbindungsabbruch startet der Launcher FiveM nach einem Countdown neu.",
  autoRejoinBlocked: "Geht nur, wenn der Launcher nach dem Spielstart geöffnet bleibt.",
  gtaFolder: "GTA-V-Ordner",
  gtaAutomatic: "Wird automatisch gesucht.",
  gtaChosen: "Selbst gewählt:",
  gtaReset: "Zurücksetzen",
  gtaPick: "Ordner wählen",
  shortcut: "Desktop-Symbol",
  shortcutHint: "Wenn du den Launcher verschiebst, lege das Symbol hier neu an.",
  shortcutCreate: "Symbol anlegen",
  shortcutCreated: "Das Symbol liegt jetzt auf deinem Desktop.",
  shortcutFailed: "Das Symbol konnte nicht angelegt werden. Prüfe, ob dein Virenschutz den Zugriff auf den Desktop sperrt.",
  diagnostics: "Diagnose kopieren",
  copied: "Diagnose kopiert",
  copyFailed: "Kopieren fehlgeschlagen",
  diagnosticsHint: "Für den Support werden Versionen, Status und Fehlercodes kopiert. Namen, IDs und Pfade bleiben privat.",
  version: (version: string) => `Version ${version}`,
};

export const shortcutTexts = {
  title: "Desktop-Symbol anlegen?",
  body: "Der Launcher braucht keine Installation. Er startet direkt aus der Datei, die du heruntergeladen hast.",
  question: "Soll auf deinem Desktop ein Symbol angelegt werden, damit du den Launcher schnell wiederfindest?",
  accept: "Symbol anlegen",
  decline: "Nein, danke",
  working: "Wird angelegt …",
  failed: "Das Symbol konnte nicht angelegt werden. In den Einstellungen kannst du es jederzeit erneut versuchen.",
  taskbar: "Lieber in der Taskleiste? Klicke dort mit der rechten Maustaste auf den Launcher und wähle „An Taskleiste anheften“.",
};

export const windowTexts = {
  title: "GVMP Launcher",
  settings: "Einstellungen",
  minimize: "Minimieren",
  close: "Schließen",
};

export function updateText(status: UpdateStatus): string {
  switch (status.phase) {
    case "available":
      return `Update ${status.version} wird geladen …`;
    case "downloading": {
      if (!status.total) {
        return "Update wird geladen …";
      }
      return `Update wird geladen … ${Math.floor((status.received / status.total) * 100)} %`;
    }
    case "installing":
      return "Update wird eingespielt. Der Launcher startet gleich neu.";
    case "download_failed":
      return "Der Download oder die Signaturprüfung ist fehlgeschlagen. Du kannst weiterspielen. Beim nächsten Start versucht es der Launcher erneut.";
    case "failed":
      return "Das Update konnte nicht eingespielt werden. Du kannst trotzdem spielen oder dir die neue Version selbst laden.";
    case "check_failed":
      return "Die Update-Prüfung ist fehlgeschlagen. Du kannst mit dieser Version spielen.";
  }
}
