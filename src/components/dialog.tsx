import { useEffect, type ReactNode } from "react";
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
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="absolute inset-0 z-40 flex animate-fade-in items-center justify-center bg-background/80 backdrop-blur-sm"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) {
          onClose();
        }
      }}
    >
      <div
        role="dialog"
        aria-modal
        aria-label={title}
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
    </div>
  );
}
