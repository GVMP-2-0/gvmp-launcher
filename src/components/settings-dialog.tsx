import { useState } from "react";
import { copyText } from "../lib/clipboard";
import { cn } from "../lib/format";
import { dialogTexts, settingsTexts, shortcutTexts } from "../lib/texts";
import type { ShortcutResult } from "../hooks/use-launcher";
import type { Settings } from "../lib/types";
import { Button } from "./button";
import { Concealed } from "./concealed";
import { Dialog } from "./dialog";

interface SettingsDialogProps {
  settings: Settings;
  settingsFailed: boolean;
  version: string;
  diagnostics: string;
  detectedGtaPath: string | null;
  notice?: string;
  shortcutResult: ShortcutResult | null;
  onCreateShortcut: () => void;
  onCloseOnPlay: (value: boolean) => void;
  onAutoRejoin: (value: boolean) => void;
  onPickFolder: () => void;
  onResetFolder: () => void;
  onClose: () => void;
}

interface SwitchRowProps {
  label: string;
  hint: string;
  testId: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (value: boolean) => void;
}

function SwitchRow({ label, hint, testId, checked, disabled = false, onChange }: SwitchRowProps) {
  const active = checked && !disabled;
  return (
    <div className="flex items-start justify-between gap-4">
      <div>
        <p className={cn("font-medium", disabled ? "text-foreground/50" : "text-foreground")}>{label}</p>
        <p className="text-xs text-muted-foreground">{hint}</p>
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={active}
        aria-label={label}
        data-testid={testId}
        disabled={disabled}
        onClick={() => onChange(!checked)}
        className={cn(
          "relative mt-0.5 h-6 w-11 shrink-0 rounded-full transition-colors disabled:opacity-50",
          active ? "bg-primary" : "bg-white/15",
        )}
      >
        <span
          className={cn(
            "absolute left-0.5 top-0.5 h-5 w-5 rounded-full bg-white transition-transform",
            active && "translate-x-5",
          )}
        />
      </button>
    </div>
  );
}

export function SettingsDialog({
  settings,
  settingsFailed,
  version,
  diagnostics,
  detectedGtaPath,
  notice,
  shortcutResult,
  onCreateShortcut,
  onCloseOnPlay,
  onAutoRejoin,
  onPickFolder,
  onResetFolder,
  onClose,
}: SettingsDialogProps) {
  const shownPath = settings.gta_path ?? detectedGtaPath;
  const [copied, setCopied] = useState<boolean | null>(null);
  return (
    <Dialog
      title={settingsTexts.title}
      testId="settings-dialog"
      wide
      onClose={onClose}
      footer={
        <>
          <span className="mr-auto self-center text-xs text-muted-foreground">{settingsTexts.version(version)}</span>
          <Button variant="primary" onClick={onClose}>
            {dialogTexts.close}
          </Button>
        </>
      }
    >
      <SwitchRow
        label={settingsTexts.closeOnPlay}
        hint={settingsTexts.closeOnPlayHint}
        testId="close-on-play"
        checked={settings.close_on_play}
        onChange={onCloseOnPlay}
      />

      <div className="mt-4">
        <SwitchRow
          label={settingsTexts.autoRejoin}
          hint={settings.close_on_play ? settingsTexts.autoRejoinBlocked : settingsTexts.autoRejoinHint}
          testId="auto-rejoin"
          checked={settings.auto_rejoin}
          disabled={settings.close_on_play}
          onChange={onAutoRejoin}
        />
      </div>

      <div className="mt-5 border-t border-white/10 pt-4">
        <p className="font-medium text-foreground">{settingsTexts.gtaFolder}</p>
        <p className="mt-0.5 break-all text-xs text-muted-foreground">
          {settings.gta_path ? `${settingsTexts.gtaChosen} ` : ""}
          {shownPath ? <Concealed data-testid="settings-gta-path">{shownPath}</Concealed> : settingsTexts.gtaAutomatic}
        </p>
        {notice && <p className="mt-2 text-[13px] leading-snug text-warning">{notice}</p>}
        <div className="mt-3 flex gap-2">
          <Button data-testid="settings-pick-folder" onClick={onPickFolder}>
            {settingsTexts.gtaPick}
          </Button>
          {settings.gta_path && (
            <Button variant="ghost" onClick={onResetFolder}>
              {settingsTexts.gtaReset}
            </Button>
          )}
        </div>
      </div>

      <div className="mt-5 flex items-start justify-between gap-4 border-t border-white/10 pt-4">
        <div>
          <p className="font-medium text-foreground">{settingsTexts.shortcut}</p>
          <p className="text-xs text-muted-foreground">{settingsTexts.shortcutHint}</p>
          <p className="mt-1.5 text-xs text-muted-foreground">{shortcutTexts.taskbar}</p>
          {shortcutResult && (
            <p
              data-testid="settings-shortcut-result"
              className={cn(
                "mt-2 text-[13px] leading-snug",
                shortcutResult === "created" ? "text-success" : "text-warning",
              )}
            >
              {shortcutResult === "created" ? settingsTexts.shortcutCreated : settingsTexts.shortcutFailed}
            </p>
          )}
        </div>
        <Button data-testid="settings-create-shortcut" onClick={onCreateShortcut}>
          {settingsTexts.shortcutCreate}
        </Button>
      </div>
      <div className="mt-5 flex items-center justify-between gap-4 border-t border-white/10 pt-4">
        <p className="text-xs text-muted-foreground">{settingsTexts.diagnosticsHint}</p>
        <Button data-testid="copy-diagnostics" onClick={async () => setCopied(await copyText(diagnostics))}>
          {copied === null ? settingsTexts.diagnostics : copied ? settingsTexts.copied : settingsTexts.copyFailed}
        </Button>
      </div>
      {settingsFailed && <p role="alert" className="mt-3 text-warning">{settingsTexts.saveFailed}</p>}
    </Dialog>
  );
}
