import { Minus, Settings as SettingsIcon, X } from "lucide-react";

import icon from "../assets/img/icon.png";
import { cn } from "../lib/format";
import { windowTexts } from "../lib/texts";

interface TitleBarProps {
  onSettings: () => void;
  onMinimize: () => void;
  onClose: () => void;
}

const control =
  "flex h-10 w-11 items-center justify-center text-muted-foreground transition hover:bg-white/10 hover:text-foreground";

export function TitleBar({ onSettings, onMinimize, onClose }: TitleBarProps) {
  return (
    <header data-tauri-drag-region className="absolute inset-x-0 top-0 z-30 flex h-10 items-center justify-between">
      <div data-tauri-drag-region className="flex items-center gap-2 pl-4 text-xs font-medium tracking-wide text-foreground/70">
        <img src={icon} alt="" className="pointer-events-none h-4 w-4" />
        <span className="pointer-events-none">{windowTexts.title}</span>
      </div>
      <div className="flex">
        <button
          type="button"
          data-testid="settings"
          aria-label={windowTexts.settings}
          title={windowTexts.settings}
          className={control}
          onClick={onSettings}
        >
          <SettingsIcon className="h-4 w-4" />
        </button>
        <button
          type="button"
          aria-label={windowTexts.minimize}
          title={windowTexts.minimize}
          className={control}
          onClick={onMinimize}
        >
          <Minus className="h-4 w-4" />
        </button>
        <button
          type="button"
          aria-label={windowTexts.close}
          title={windowTexts.close}
          className={cn(control, "hover:bg-destructive hover:text-white")}
          onClick={onClose}
        >
          <X className="h-4 w-4" />
        </button>
      </div>
    </header>
  );
}
