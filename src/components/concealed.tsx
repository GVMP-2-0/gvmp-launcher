import type { HTMLAttributes } from "react";

import { cn } from "../lib/format";

interface ConcealedProps extends HTMLAttributes<HTMLElement> {
  as?: "span" | "code";
}

export function Concealed({ as: Tag = "span", className, ...props }: ConcealedProps) {
  return (
    <Tag
      data-concealed
      className={cn("blur-[5px] transition-[filter] duration-150 hover:blur-[0px] hover:delay-300", className)}
      {...props}
    />
  );
}
