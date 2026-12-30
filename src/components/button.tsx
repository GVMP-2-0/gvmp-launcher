import type { ButtonHTMLAttributes } from "react";

import { cn } from "../lib/format";

type Variant = "primary" | "secondary" | "ghost";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
}

const variants: Record<Variant, string> = {
  primary:
    "bg-gradient-to-t from-primary-dark to-primary-light text-primary-foreground shadow-[0_6px_18px_-8px_hsl(var(--primary))] hover:brightness-110",
  secondary: "border border-white/10 bg-white/[0.07] text-foreground hover:bg-white/[0.14]",
  ghost: "text-muted-foreground hover:bg-white/[0.08] hover:text-foreground",
};

export function Button({ variant = "secondary", className, type = "button", ...props }: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(
        "inline-flex h-8 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-md px-3 text-[13px] font-semibold transition",
        "focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary",
        "disabled:pointer-events-none disabled:opacity-50",
        variants[variant],
        className,
      )}
      {...props}
    />
  );
}
