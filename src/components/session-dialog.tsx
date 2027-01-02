import { LoaderCircle, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";

import type { SessionState } from "../hooks/use-launcher";
import { dialogTexts, sessionTexts } from "../lib/texts";
import { Button } from "./button";
import { Diagnostics } from "./diagnostics";
import { Dialog } from "./dialog";

const TICK_MS = 250;

interface SessionDialogProps {
  session: SessionState;
  diagnostics: string;
  onRetry?: () => void;
  onCancel: () => void;
  onDismiss: () => void;
}

function useSecondsLeft(until: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (until === null) {
      return;
    }
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), TICK_MS);
    return () => window.clearInterval(timer);
  }, [until]);
  return until === null ? 0 : Math.max(0, Math.ceil((until - now) / 1000));
}

export function SessionDialog({ session, diagnostics, onCancel, onDismiss, onRetry }: SessionDialogProps) {
  const failed = session.stage === "failed";
  const retry =
    failed && (session.outcome === "server_starting" || session.outcome === "server_info_failed") && onRetry;
  const seconds = useSecondsLeft(failed ? null : session.until);
  const blocked = session.stage === "close_blocked";
  const text = failed ? session.message : session.stage === "lost" ? sessionTexts.lost(seconds) : sessionTexts[session.stage];
  const Icon = failed || blocked ? TriangleAlert : LoaderCircle;

  return (
    <Dialog
      title={failed ? sessionTexts.failedTitle : sessionTexts.title[session.reason]}
      testId={`session-${session.stage}`}
      onClose={failed ? onDismiss : () => undefined}
      footer={
        failed ? (
          <>
            <Button variant={retry ? "ghost" : "primary"} data-testid="session-dismiss" onClick={onDismiss}>
              {dialogTexts.close}
            </Button>
            {retry && (
              <Button variant="primary" onClick={retry}>
                {sessionTexts.retry}
              </Button>
            )}
          </>
        ) : (
          <Button data-testid="session-cancel" onClick={onCancel}>
            {sessionTexts.cancel}
          </Button>
        )
      }
    >
      <p className="flex items-start gap-2.5">
        <Icon
          className={
            failed || blocked
              ? "mt-0.5 h-4 w-4 shrink-0 text-warning"
              : "mt-0.5 h-4 w-4 shrink-0 animate-spin text-primary"
          }
        />
        <span data-testid="session-text">{text}</span>
      </p>
      {failed && <Diagnostics report={diagnostics} />}
    </Dialog>
  );
}
