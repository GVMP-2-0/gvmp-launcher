import { Download, Globe, LifeBuoy, MessageCircle, type LucideIcon } from "lucide-react";
import { useState, type ReactNode } from "react";

import background from "./assets/img/background.webp";
import logo from "./assets/img/logo.png";
import { AttentionDialog } from "./components/attention-dialog";
import { ComponentCard } from "./components/component-card";
import { Concealed } from "./components/concealed";
import { DiscordHelpDialog } from "./components/discord-help-dialog";
import { PlayPanel } from "./components/play-panel";
import { Button } from "./components/button";
import { ProgressBar } from "./components/progress-bar";
import { SessionDialog } from "./components/session-dialog";
import { SettingsDialog } from "./components/settings-dialog";
import { ShortcutDialog } from "./components/shortcut-dialog";
import { TeamspeakId } from "./components/teamspeak-id";
import { TitleBar } from "./components/title-bar";
import { useLauncher } from "./hooks/use-launcher";
import type { Backend } from "./lib/backend";
import { isUpdating } from "./lib/launcher";
import { headerTexts, identityTexts, linkLabels, updateText } from "./lib/texts";
import type { ComponentId, Identity, LinkKey, UpdateStatus } from "./lib/types";

interface AppProps {
  backend: Backend;
}

const links: Array<{ key: LinkKey; icon: LucideIcon }> = [
  { key: "website", icon: Globe },
  { key: "discord", icon: MessageCircle },
  { key: "help", icon: LifeBuoy },
];

function updateProgress(status: UpdateStatus): number | null {
  if (status.phase !== "downloading" || !status.total) {
    return null;
  }
  return (status.received / status.total) * 100;
}

interface IdentityView {
  summary?: ReactNode;
  warning?: string;
  extra?: ReactNode;
}

function identityView(id: ComponentId, identity: Identity | null, onLink: () => void): IdentityView {
  if (id === "discord" && identity?.discord.state === "signed_in") {
    return {
      summary: (
        <>
          {identityTexts.discordSignedIn} <Concealed>{identity.discord.name}</Concealed>
        </>
      ),
    };
  }
  if (id === "discord" && identity?.discord.state === "signed_out") {
    return { warning: identityTexts.discordSignedOut };
  }
  if (id === "teamspeak" && identity?.teamspeak.state === "connected") {
    return {
      summary: identityTexts.teamspeakConnected,
      extra: <TeamspeakId uid={identity.teamspeak.uid} onLink={onLink} />,
    };
  }
  return {};
}

export function App({ backend }: AppProps) {
  const launcher = useLauncher(backend);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const { update, play } = launcher;
  const updating = isUpdating(update);
  const gta = launcher.launcher?.components.find((component) => component.id === "gta");
  const otherDialog =
    settingsOpen || play.attention !== null || launcher.session !== null || launcher.discordHelp !== "closed";

  return (
    <main className="relative h-full w-full overflow-hidden bg-background">
      <img
        src={background}
        alt=""
        className="absolute inset-y-0 left-[-72%] h-full w-[180%] max-w-none object-cover"
      />
      <div className="absolute inset-0 bg-gradient-to-r from-background/20 via-background/70 to-background/90" />
      <div className="absolute inset-0 bg-gradient-to-t from-background/85 via-background/10 to-background/55" />

      <TitleBar
        onSettings={() => setSettingsOpen(true)}
        onMinimize={() => void backend.minimize()}
        onClose={() => void backend.close()}
      />

      <div className="absolute inset-0 flex pt-10">
        <aside className="flex w-[372px] shrink-0 flex-col justify-between px-9 pb-7 pt-10">
          <img src={logo} alt="GVMP – German Roleplay" className="w-[264px] drop-shadow-[0_8px_24px_rgba(0,0,0,0.6)]" />

          <div className="flex flex-col gap-6">
            {update && (
              <div
                data-testid="update-banner"
                className="animate-fade-up rounded-lg border border-primary/40 bg-black/65 px-4 py-2.5 text-center text-[13px] leading-snug backdrop-blur-md"
              >
                {updateText(update)}
                {updating && <ProgressBar value={updateProgress(update)} className="mt-2" />}
                {update.phase === "failed" && (
                  <Button
                    data-testid="update-download"
                    className="mt-2 w-full"
                    onClick={() => void backend.openLink("download")}
                  >
                    <Download className="h-3.5 w-3.5" />
                    {linkLabels.download}
                  </Button>
                )}
              </div>
            )}
            <PlayPanel
              launcher={launcher.launcher}
              play={play}
              updating={updating}
              installing={launcher.busy}
              onPlay={() => void launcher.startPlay()}
            />
            <nav className="flex items-center justify-between border-t border-white/10 pt-4">
              <div className="flex gap-1">
                {links.map(({ key, icon: Icon }) => (
                  <button
                    key={key}
                    type="button"
                    data-testid={`link-${key}`}
                    onClick={() => void backend.openLink(key)}
                    className="flex h-8 items-center gap-1.5 rounded-md px-2 text-[13px] text-foreground/70 transition hover:bg-white/10 hover:text-foreground"
                  >
                    <Icon className="h-3.5 w-3.5" />
                    {linkLabels[key]}
                  </button>
                ))}
              </div>
              <span className="text-xs text-foreground/40">{launcher.version && `v${launcher.version}`}</span>
            </nav>
          </div>
        </aside>

        <section className="flex min-w-0 flex-1 flex-col pb-6 pl-2 pr-6 pt-6">
          <header className="mb-4 px-1">
            <h1 className="text-xl font-semibold leading-tight">{headerTexts.title}</h1>
            <p className="mt-0.5 text-[13px] text-foreground/65">{headerTexts.subtitle}</p>
          </header>
          <div className="scrollbar-thin -mr-2 flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto pr-2">
            {launcher.launcher?.components.map((component, index) => (
              <ComponentCard
                key={component.id}
                index={index}
                state={component}
                disabled={updating || play.running}
                activity={launcher.activities[component.id]}
                failure={launcher.failures[component.id]}
                notice={launcher.notices[component.id]}
                {...identityView(component.id, launcher.identity, () => void backend.openLink("connections"))}
                onAction={(action) => void launcher.runAction(component.id, action)}
                onCancel={() => launcher.cancelInstall(component.id)}
              />
            ))}
          </div>
        </section>
      </div>

      {play.attention && (
        <AttentionDialog
          attention={play.attention}
          onRetry={() => void launcher.startPlay()}
          onIgnore={() => void launcher.startPlay(play.attention ?? undefined)}
          onCancel={launcher.cancelPlay}
        />
      )}

      {launcher.session && (
        <SessionDialog
          session={launcher.session}
          onCancel={launcher.cancelSession}
          onDismiss={launcher.dismissSession}
        />
      )}

      {launcher.discordHelp !== "closed" && (
        <DiscordHelpDialog
          restarting={launcher.discordHelp === "restarting"}
          closeFailed={launcher.discordHelp === "close_failed"}
          onRestart={() => void launcher.restartGame()}
          onCancel={launcher.closeDiscordHelp}
        />
      )}

      {settingsOpen && (
        <SettingsDialog
          settings={launcher.settings}
          settingsFailed={launcher.settingsFailed}
          version={launcher.version}
          diagnostics={launcher.diagnostics}
          detectedGtaPath={gta?.status === "ready" ? gta.detail : null}
          notice={launcher.notices.gta}
          shortcutResult={launcher.shortcutResult}
          onCreateShortcut={() => void launcher.createShortcut()}
          onCloseOnPlay={(value) => void launcher.setCloseOnPlay(value)}
          onAutoRejoin={(value) => void launcher.setAutoRejoin(value)}
          onPickFolder={() => void launcher.runAction("gta", "pick_folder")}
          onResetFolder={() => void launcher.clearGtaFolder()}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {launcher.shortcutOffer !== "closed" && !otherDialog && (
        <ShortcutDialog
          offer={launcher.shortcutOffer}
          onAccept={() => void launcher.acceptShortcutOffer()}
          onClose={launcher.closeShortcutOffer}
        />
      )}
    </main>
  );
}
