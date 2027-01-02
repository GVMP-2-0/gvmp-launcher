import { useState } from "react";
import { copyText } from "../lib/clipboard";
import { settingsTexts } from "../lib/texts";
import { Button } from "./button";

export function Diagnostics({ report }: { report: string }) {
  const [result, setResult] = useState<{ report: string; copied: boolean } | null>(null);
  const copied = result?.report === report ? result.copied : null;
  return (
    <div className="mt-5 flex items-center justify-between gap-4 border-t border-white/10 pt-4">
      <p className="text-xs text-muted-foreground">{settingsTexts.diagnosticsHint}</p>
      <Button
        data-testid="copy-diagnostics"
        aria-live="polite"
        onClick={async () => setResult({ report, copied: await copyText(report) })}
      >
        {copied === null ? settingsTexts.diagnostics : copied ? settingsTexts.copied : settingsTexts.copyFailed}
      </Button>
    </div>
  );
}
