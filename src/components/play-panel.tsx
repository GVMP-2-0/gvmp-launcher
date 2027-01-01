import { LoaderCircle, Play } from "lucide-react";

import type { PlayState } from "../hooks/use-launcher";
import { cn } from "../lib/format";
import { playStepText, playTexts } from "../lib/texts";

interface PlayPanelProps {
  canPlay: boolean;
  remaining: number | null;
  play: PlayState;
  updating: boolean;
  installing: boolean;
  onPlay: () => void;
}

export function PlayPanel({ canPlay, remaining, play, updating, installing, onPlay }: PlayPanelProps) {
  const enabled = canPlay && !play.running && !updating && !installing;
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
  } else if (canPlay) {
    note = playTexts.allReady;
    noteTone = "text-muted-foreground";
  } else {
    note = remaining === null ? playStepText.checking : playTexts.open(remaining);
  }

  return (
    <div className="flex flex-col gap-3">
      <button
        type="button"
        data-testid="play"
        disabled={!enabled}
        onClick={onPlay}
        title={playTexts.buttonHint}
        className={cn(
          "group flex h-[58px] items-center justify-center gap-3 rounded-md font-display text-[22px] font-semibold transition duration-200",
          enabled
            ? "bg-primary text-primary-foreground hover:bg-foreground active:scale-[.98]"
            : "border border-white/10 bg-muted text-muted-foreground/65",
        )}
      >
        {play.running ? (
          <LoaderCircle className="h-5 w-5 animate-spin" />
        ) : (
          <Play className="h-[18px] w-[18px] fill-current transition-transform group-hover:translate-x-0.5" />
        )}
        {playTexts.button}
      </button>
      <p data-testid="play-note" role="status" className={cn("min-h-5 text-center text-[13px] leading-5", noteTone)}>
        {note}
      </p>
    </div>
  );
}
