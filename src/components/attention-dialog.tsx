import { canIgnoreAttention } from "../lib/launcher";
import { attentionTexts, dialogTexts } from "../lib/texts";
import type { Attention } from "../lib/types";
import { Button } from "./button";
import { Dialog } from "./dialog";

interface AttentionDialogProps {
  attention: Attention;
  onRetry: () => void;
  onIgnore: () => void;
  onCancel: () => void;
}

export function AttentionDialog({ attention, onRetry, onIgnore, onCancel }: AttentionDialogProps) {
  const text = attentionTexts[attention];
  return (
    <Dialog
      title={text.title}
      testId={`attention-${attention}`}
      onClose={onCancel}
      footer={
        <>
          <Button variant="ghost" onClick={onCancel}>
            {dialogTexts.cancel}
          </Button>
          {canIgnoreAttention(attention) && (
            <Button data-testid="attention-ignore" onClick={onIgnore}>
              {dialogTexts.connectAnyway}
            </Button>
          )}
          <Button variant="primary" data-testid="attention-retry" onClick={onRetry}>
            {text.retry}
          </Button>
        </>
      }
    >
      <p>{text.body}</p>
      <ol className="mt-3 space-y-1.5">
        {text.steps.map((step, index) => (
          <li key={step} className="flex gap-2.5">
            <span className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-primary/20 text-xs font-semibold text-primary">
              {index + 1}
            </span>
            <span>{step}</span>
          </li>
        ))}
      </ol>
    </Dialog>
  );
}
