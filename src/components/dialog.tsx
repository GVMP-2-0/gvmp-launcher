import { useLayoutEffect, useRef, type ReactNode } from "react";
import { cn } from "../lib/format";

interface DialogProps {
  title: string;
  testId: string;
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
  footer: ReactNode;
}

export function Dialog({ title, testId, wide = false, onClose, children, footer }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);

  return (
    <dialog
      ref={ref}
      aria-label={title}
      className="m-0 h-full max-h-none w-full max-w-none animate-fade-in items-center justify-center bg-background/80 text-foreground backdrop-blur-sm backdrop:bg-transparent open:flex"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        data-testid={testId}
        className={cn(
          "scrollbar-thin max-h-[calc(100%-3rem)] animate-fade-up overflow-y-auto rounded-xl border border-white/10 bg-muted p-6 shadow-2xl",
          wide ? "w-[584px]" : "w-[460px]",
        )}
      >
        <h2 className="font-display text-2xl font-semibold leading-tight">{title}</h2>
        <div className="mt-3 text-sm leading-relaxed text-foreground/80">{children}</div>
        <div className="mt-6 flex flex-wrap justify-end gap-2">{footer}</div>
      </div>
    </dialog>
  );
}
