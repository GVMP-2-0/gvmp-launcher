import { Download, Globe, LifeBuoy, MessageCircle, type LucideIcon } from "lucide-react";
import { useState, type ReactNode } from "react";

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
import { cn } from "./lib/format";
import { isUpdating } from "./lib/launcher";
import { headerTexts, identityTexts, linkLabels, playTexts, updateText } from "./lib/texts";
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
          {identityTexts.discordSignedIn} <Concealed title={identity.discord.name}>{identity.discord.name}</Concealed>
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
  const canStart = Boolean(launcher.launcher?.can_play) && !play.running && !updating && !launcher.busy;
  const components = launcher.launcher?.components ?? [];
  const gta = components.find((component) => component.id === "gta");
  const ready = components.filter((component) => component.status === "ready").length;
  const otherDialog =
    settingsOpen || play.attention !== null || launcher.session !== null || launcher.discordHelp !== "closed";
  const retrySession = () => {
    launcher.dismissSession();
    void launcher.startPlay();
  };

  return (
    <main className="relative h-full w-full overflow-hidden bg-background">
      <TitleBar
        version={launcher.version}
        onSettings={() => setSettingsOpen(true)}
        onMinimize={() => void backend.minimize()}
        onClose={() => void backend.close()}
      />

      <div className="flex h-full">
        <aside className="relative flex w-[480px] shrink-0 flex-col items-center justify-between pb-6 pt-20">
          <div className="landscape" aria-hidden />
          <div className="relative flex flex-col items-center gap-5">
            <p className="eyebrow">{headerTexts.eyebrow}</p>
            <img src={logo} alt="GVMP – German Roleplay" className="w-[286px] drop-shadow-[0_6px_15px_rgba(23,17,31,0.5)]" />
          </div>

          <div className="relative flex w-[344px] flex-col gap-5">
            {update && (
              <div
                data-testid="update-banner"
                className="animate-fade-up rounded-lg border border-primary/40 bg-background/90 px-4 py-2.5 text-center text-[13px] leading-snug backdrop-blur-md"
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
              canPlay={canStart}
              remaining={launcher.launcher ? components.length - ready : null}
              play={play}
              updating={updating}
              installing={launcher.busy}
              onPlay={() => void launcher.startPlay()}
            />
            <nav className="flex items-center justify-center gap-5 border-t border-white/10 pt-3">
              {links.map(({ key, icon: Icon }) => (
                <button
                  key={key}
                  type="button"
                  data-testid={`link-${key}`}
                  onClick={() => void backend.openLink(key)}
                  className="flex h-8 items-center gap-2 rounded-md px-2 text-[13px] font-medium text-muted-foreground transition hover:text-foreground"
                >
                  <Icon className="h-3.5 w-3.5" />
                  {linkLabels[key]}
                </button>
              ))}
            </nav>
          </div>
        </aside>

        <section className="flex min-w-0 flex-1 flex-col px-9 pb-9 pt-[72px]">
          <header className="mb-5">
            <div className="flex items-baseline justify-between">
              <h1 className="font-display text-[30px] font-semibold leading-tight tracking-[-0.015em]">{headerTexts.title}</h1>
              {launcher.launcher && (
                <span className="text-[13px] font-medium text-muted-foreground">{playTexts.progress(ready, components.length)}</span>
              )}
            </div>
            <div className="mt-4 flex gap-1.5" aria-hidden>
              {components.map((component) => (
                <div
                  key={component.id}
                  className={cn(
                    "h-1 flex-1 rounded-full transition-colors duration-300",
                    component.status === "ready" ? "bg-primary-light" : "bg-white/15",
                  )}
                />
              ))}
            </div>
          </header>
          <div className="scrollbar-thin -mr-3 flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto pr-3">
            {components.map((component, index) => (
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
          diagnostics={launcher.diagnostics}
          onCancel={launcher.cancelSession}
          onDismiss={launcher.dismissSession}
          onRetry={canStart ? retrySession : undefined}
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
