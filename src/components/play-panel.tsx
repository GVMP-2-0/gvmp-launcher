import { LoaderCircle, Play } from "lucide-react";

import type { PlayState } from "../hooks/use-launcher";
import { cn } from "../lib/format";
import { playStepText, playTexts } from "../lib/texts";
import type { LauncherState } from "../lib/types";

interface PlayPanelProps {
  launcher: LauncherState | null;
  play: PlayState;
  updating: boolean;
  installing: boolean;
  onPlay: () => void;
}

export function PlayPanel({ launcher, play, updating, installing, onPlay }: PlayPanelProps) {
  const components = launcher?.components ?? [];
  const total = components.length || 5;
  const ready = components.filter((component) => component.status === "ready").length;
  const canPlay = Boolean(launcher?.can_play) && !play.running && !updating && !installing;

  let note: string;
  let noteTone = "text-foreground/70";
  if (play.running) {
    note = playStepText[play.step ?? "checking"];
    noteTone = "text-foreground";
  } else if (updating || installing) {
    note = updating ? playTexts.updating : playTexts.installing;
  } else if (play.failed) {
    note = playTexts.failed;
    noteTone = "text-red-300";
  } else if (play.started) {
    note = playTexts.started;
    noteTone = "text-success";
  } else if (launcher?.can_play) {
    note = playTexts.allReady;
    noteTone = "text-success";
  } else {
    note = launcher ? playTexts.open(total - ready) : playStepText.checking;
  }

  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center justify-between text-xs font-medium uppercase tracking-[0.14em] text-foreground/70">
        <span>{playTexts.progress(ready, total)}</span>
      </div>
      <div className="flex gap-1.5" aria-hidden>
        {Array.from({ length: total }, (_, index) => (
          <div
            key={index}
            className={cn(
              "h-1.5 flex-1 rounded-full transition-colors duration-300",
              components[index]?.status === "ready"
                ? "bg-gradient-to-r from-primary-dark to-primary-light"
                : "bg-white/15",
            )}
          />
        ))}
      </div>

      <button
        type="button"
        data-testid="play"
        disabled={!canPlay}
        onClick={onPlay}
        className={cn(
          "group mt-2 flex h-[60px] w-full items-center justify-between rounded-xl pl-5 pr-3 text-left transition",
          "focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary",
          canPlay
            ? "bg-gradient-to-t from-primary-dark to-primary-light text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.28),0_10px_24px_-14px_hsl(var(--primary))] hover:brightness-110 active:scale-[0.99]"
            : "border border-white/10 bg-white/[0.05] text-foreground/40 backdrop-blur-md",
        )}
      >
        <span className="flex flex-col">
          <span className="text-[17px] font-semibold leading-tight">{playTexts.button}</span>
          <span className={cn("text-xs leading-tight", canPlay ? "text-white/80" : "text-foreground/40")}>
            {playTexts.buttonHint}
          </span>
        </span>
        <span
          className={cn(
            "flex h-9 w-9 items-center justify-center rounded-full transition-transform",
            canPlay ? "bg-black/20 group-hover:translate-x-0.5" : "bg-white/[0.06]",
          )}
        >
          {play.running ? (
            <LoaderCircle className="h-[18px] w-[18px] animate-spin text-foreground/80" />
          ) : (
            <Play className="h-4 w-4 translate-x-[1px] fill-current" />
          )}
        </span>
      </button>

      <p data-testid="play-note" className={cn("min-h-[20px] text-center text-[13px] leading-snug", noteTone)}>
        {note}
      </p>
    </div>
  );
}
