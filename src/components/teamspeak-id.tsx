import { Check, Copy, ExternalLink } from "lucide-react";
import { useEffect, useState } from "react";

import { copyText } from "../lib/clipboard";
import { identityTexts, linkLabels } from "../lib/texts";
import { Concealed } from "./concealed";

const COPIED_NOTE_MS = 2000;

interface TeamspeakIdProps {
  uid: string;
  onLink: () => void;
}

export function TeamspeakId({ uid, onLink }: TeamspeakIdProps) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) {
      return;
    }
    const timer = window.setTimeout(() => setCopied(false), COPIED_NOTE_MS);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const Icon = copied ? Check : Copy;
  return (
    <div className="mt-2 flex items-center gap-2 pl-[54px] text-xs">
      <span className="shrink-0 text-muted-foreground">{identityTexts.teamspeakId}</span>
      <Concealed
        as="code"
        data-testid="teamspeak-id"
        className="min-w-0 select-all truncate rounded bg-white/[0.07] px-1.5 py-0.5 font-mono text-[12px] text-foreground/90"
      >
        {uid}
      </Concealed>
      <button
        type="button"
        data-testid="teamspeak-id-copy"
        onClick={() => void copyText(uid).then(setCopied)}
        className="flex h-6 shrink-0 items-center gap-1 rounded px-1.5 font-medium text-foreground/75 transition hover:bg-white/10 hover:text-foreground"
      >
        <Icon className={copied ? "h-3.5 w-3.5 text-success" : "h-3.5 w-3.5"} />
        {copied ? identityTexts.copied : identityTexts.copy}
      </button>
      <button
        type="button"
        data-testid="teamspeak-id-link"
        title={identityTexts.linkHint}
        onClick={onLink}
        className="flex h-6 shrink-0 items-center gap-1 rounded px-1.5 font-medium text-foreground/75 transition hover:bg-white/10 hover:text-foreground"
      >
        <ExternalLink className="h-3.5 w-3.5" />
        {linkLabels.connections}
      </button>
    </div>
  );
}
