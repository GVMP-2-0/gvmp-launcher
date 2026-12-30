import { cn } from "../lib/format";

interface ProgressBarProps {
  value: number | null;
  className?: string;
}

export function ProgressBar({ value, className }: ProgressBarProps) {
  const percent = value === null ? null : Math.max(0, Math.min(100, value));
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={percent ?? undefined}
      className={cn("relative h-1 overflow-hidden rounded-full bg-white/10", className)}
    >
      {percent === null ? (
        <div className="absolute inset-y-0 w-2/5 animate-sweep rounded-full bg-gradient-to-r from-primary-dark to-primary-light" />
      ) : (
        <div
          className="h-full rounded-full bg-gradient-to-r from-primary-dark to-primary-light transition-[width] duration-200"
          style={{ width: `${percent}%` }}
        />
      )}
    </div>
  );
}
