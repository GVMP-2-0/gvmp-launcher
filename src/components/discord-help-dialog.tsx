import { LoaderCircle } from "lucide-react";

import { dialogTexts, discordHelpTexts } from "../lib/texts";
import { Button } from "./button";
import { Dialog } from "./dialog";

interface DiscordHelpDialogProps {
  restarting: boolean;
  closeFailed: boolean;
  onRestart: () => void;
  onCancel: () => void;
}

export function DiscordHelpDialog({ restarting, closeFailed, onRestart, onCancel }: DiscordHelpDialogProps) {
  return (
    <Dialog
      title={discordHelpTexts.title}
      testId="discord-help"
      onClose={restarting ? () => undefined : onCancel}
      footer={
        <>
          <Button variant="ghost" disabled={restarting} onClick={onCancel}>
            {dialogTexts.cancel}
          </Button>
          <Button variant="primary" data-testid="discord-help-restart" disabled={restarting} onClick={onRestart}>
            {restarting && <LoaderCircle className="h-3.5 w-3.5 animate-spin" />}
            {restarting ? discordHelpTexts.restarting : discordHelpTexts.restart}
          </Button>
        </>
      }
    >
      <p>{discordHelpTexts.body}</p>
      <ol className="mt-3 space-y-1.5">
        {discordHelpTexts.steps.map((step, index) => (
          <li key={step} className="flex gap-2.5">
            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/20 text-xs font-semibold text-primary">
              {index + 1}
            </span>
            <span>{step}</span>
          </li>
        ))}
      </ol>
      {closeFailed && <p role="alert" className="mt-3 text-warning">{discordHelpTexts.closeFailed}</p>}
    </Dialog>
  );
}
