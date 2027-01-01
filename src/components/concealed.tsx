import type { HTMLAttributes, ReactNode } from "react";

import { cn } from "../lib/format";

interface ConcealedProps extends HTMLAttributes<HTMLElement> {
  as?: "span" | "code";
  cover?: ReactNode;
}

export function Concealed({ as: Tag = "span", className, children, cover, ...props }: ConcealedProps) {
  return (
    <Tag
      data-concealed
      tabIndex={0}
      className={cn("concealed", className)}
      {...props}
    >
      <span className="concealed-label">{cover ?? "••••••••"}</span>
      <span className="concealed-value">{children}</span>
    </Tag>
  );
}
