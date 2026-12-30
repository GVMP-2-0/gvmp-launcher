import { LoaderCircle } from "lucide-react";

import type { ShortcutOffer } from "../hooks/use-launcher";
import { dialogTexts, shortcutTexts } from "../lib/texts";
import { Button } from "./button";
import { Dialog } from "./dialog";

interface ShortcutDialogProps {
  offer: Exclude<ShortcutOffer, "closed">;
  onAccept: () => void;
  onClose: () => void;
}

export function ShortcutDialog({ offer, onAccept, onClose }: ShortcutDialogProps) {
  const working = offer === "working";
  if (offer === "failed") {
    return (
      <Dialog
        title={shortcutTexts.title}
        testId="shortcut-dialog"
        onClose={onClose}
        footer={
          <Button variant="primary" onClick={onClose}>
            {dialogTexts.close}
          </Button>
        }
      >
        <p data-testid="shortcut-failed" className="text-warning">
          {shortcutTexts.failed}
        </p>
      </Dialog>
    );
  }
  return (
    <Dialog
      title={shortcutTexts.title}
      testId="shortcut-dialog"
      onClose={working ? () => undefined : onClose}
      footer={
        <>
          <Button variant="ghost" data-testid="shortcut-decline" disabled={working} onClick={onClose}>
            {shortcutTexts.decline}
          </Button>
          <Button variant="primary" data-testid="shortcut-accept" disabled={working} onClick={onAccept}>
            {working && <LoaderCircle className="h-3.5 w-3.5 animate-spin" />}
            {working ? shortcutTexts.working : shortcutTexts.accept}
          </Button>
        </>
      }
    >
      <p>{shortcutTexts.body}</p>
      <p className="mt-2">{shortcutTexts.question}</p>
      <p className="mt-3 text-xs text-muted-foreground">{shortcutTexts.taskbar}</p>
    </Dialog>
  );
}
