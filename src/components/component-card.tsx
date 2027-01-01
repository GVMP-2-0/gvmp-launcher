import {
  AudioLines,
  CircleAlert,
  CircleCheck,
  Folder,
  Gamepad2,
  Headphones,
  LoaderCircle,
  Lock,
  MessageCircle,
  Rocket,
  TriangleAlert,
  type LucideIcon,
} from "lucide-react";

import { cn } from "../lib/format";
import {
  actionLabel,
  activityText,
  cardTexts,
  componentNames,
  componentPurpose,
  failureText,
  statusText,
  type Activity,
} from "../lib/texts";
import type { ReactNode } from "react";

import type { Action, ComponentId, ComponentState, InstallFailure } from "../lib/types";
import { Button } from "./button";
import { Concealed } from "./concealed";
import { ProgressBar } from "./progress-bar";

interface ComponentCardProps {
  index: number;
  state: ComponentState;
  disabled: boolean;
  activity?: Activity;
  failure?: InstallFailure;
  notice?: string;
  summary?: ReactNode;
  warning?: string;
  extra?: ReactNode;
  onAction: (action: Action) => void;
  onCancel: () => void;
}

type Tone = "ready" | "busy" | "error" | "warning" | "blocked" | "idle";

const icons: Record<ComponentId, LucideIcon> = {
  gta: Gamepad2,
  fivem: Rocket,
  teamspeak: Headphones,
  voice_plugin: AudioLines,
  discord: MessageCircle,
};

const frame: Record<Tone, string> = {
  ready: "border-white/[0.07]",
  busy: "border-primary/40",
  error: "border-destructive/50",
  warning: "border-warning/35",
  blocked: "border-white/[0.06] opacity-70",
  idle: "border-white/10",
};

const tile: Record<Tone, string> = {
  ready: "bg-primary-light/10 text-primary-light",
  busy: "bg-primary/15 text-primary",
  error: "bg-destructive/20 text-red-400",
  warning: "bg-warning/15 text-warning",
  blocked: "bg-white/[0.05] text-muted-foreground",
  idle: "bg-white/[0.08] text-foreground/85",
};

function progressValue(activity: Activity): number | null {
  if (activity.phase !== "downloading" || !activity.total) {
    return null;
  }
  return (activity.received / activity.total) * 100;
}

export function ComponentCard({
  index,
  state,
  disabled,
  activity,
  failure,
  notice,
  summary,
  warning,
  extra,
  onAction,
  onCancel,
}: ComponentCardProps) {
  const Icon = icons[state.id];
  const optionalInstall = state.status === "ready" && state.actions.includes("install");
  const busy = state.status === "ready" && !optionalInstall ? undefined : activity;
  const error = busy || (state.status === "ready" && !optionalInstall) ? undefined : failure;
  const isReady = state.status === "ready" && !busy && !error;
  const waiting = state.reason === "setup_running";
  const tone: Tone = isReady
    ? "ready"
    : busy || waiting
      ? "busy"
      : error
        ? "error"
        : state.status === "action_required"
          ? "warning"
          : state.status === "blocked"
            ? "blocked"
            : "idle";

  const offered = busy || error ? [] : state.actions;
  const stores = offered.filter((action) => action.startsWith("open_"));
  const direct = offered.filter((action) => !action.startsWith("open_"));
  const stacked = offered.length > 1;
  const cancellable = busy?.phase === "preparing" || busy?.phase === "downloading";
  const description = state.voice_version ? statusText(state) : componentPurpose[state.id];

  const renderAction = (action: Action, primary: boolean) => (
    <Button
      key={action}
      variant={primary ? "primary" : "secondary"}
      data-testid={`action-${state.id}-${action}`}
      disabled={disabled}
      onClick={() => onAction(action)}
    >
      {actionLabel(state.id, action, state)}
    </Button>
  );

  return (
    <section
      data-testid={`card-${state.id}`}
      data-tone={tone}
      className={cn(
        "flex flex-auto animate-fade-up flex-col justify-center rounded-xl border bg-white/[0.035] px-4 py-2 transition-colors",
        frame[tone],
      )}
      style={{ animationDelay: `${index * 45}ms` }}
    >
      <div className="flex items-center gap-3.5">
        <div className={cn("flex h-11 w-11 shrink-0 items-center justify-center rounded-lg", tile[tone])}>
          <Icon className="h-[22px] w-[22px]" strokeWidth={1.8} />
        </div>

        <div className="min-w-0 flex-1">
          <h2 className="font-display text-[18px] font-semibold leading-tight">{componentNames[state.id]}</h2>

          {isReady && !warning && (
            <p className="mt-1 truncate text-[13px] leading-[18px] text-muted-foreground">
              {summary ? (
                <span data-testid={`detail-${state.id}`}>{summary}</span>
              ) : state.detail && !optionalInstall ? (
                <Concealed
                  data-testid={`detail-${state.id}`}
                  className="w-full truncate"
                  title={state.detail}
                  cover={
                    <>
                      {description}
                      <Folder className="ml-2 inline h-3.5 w-3.5 text-muted-foreground/70" />
                    </>
                  }
                >
                  {state.detail}
                </Concealed>
              ) : (
                <>
                  {description}
                  {optionalInstall && state.voice_version && ` · Verfügbar: ${state.voice_version.target}`}
                </>
              )}
            </p>
          )}

          {isReady && warning && (
            <p
              data-testid={`warning-${state.id}`}
              className="mt-1 flex items-start gap-1.5 text-[13px] leading-snug text-warning"
            >
              <TriangleAlert className="mt-[1px] h-3.5 w-3.5 shrink-0" />
              <span>{warning}</span>
            </p>
          )}

          {busy && (
            <div className="mt-1">
              <p className="flex items-start gap-1.5 text-[13px] leading-snug text-foreground/90">
                <LoaderCircle className="mt-[1px] h-3.5 w-3.5 shrink-0 animate-spin text-primary" />
                <span>{activityText(state.id, busy)}</span>
              </p>
              <ProgressBar value={progressValue(busy)} className="mt-2" />
            </div>
          )}

          {error && (
            <p className="mt-1 flex items-start gap-1.5 text-[13px] leading-snug text-red-300">
              <CircleAlert className="mt-[1px] h-3.5 w-3.5 shrink-0" />
              <span>{failureText(error)}</span>
            </p>
          )}

          {!isReady && !busy && !error && (
            <p
              className={cn(
                "mt-1 flex items-start gap-1.5 text-[13px] leading-snug",
                tone === "warning" ? "text-warning" : tone === "busy" ? "text-foreground/90" : "text-foreground/75",
              )}
            >
              {waiting && <LoaderCircle className="mt-[1px] h-3.5 w-3.5 shrink-0 animate-spin text-primary" />}
              {tone === "warning" && <TriangleAlert className="mt-[1px] h-3.5 w-3.5 shrink-0" />}
              {tone === "blocked" && <Lock className="mt-[1px] h-3.5 w-3.5 shrink-0" />}
              <span>{statusText(state)}</span>
            </p>
          )}

          {notice && !isReady && !busy && <p className="mt-1 text-[13px] leading-snug text-warning">{notice}</p>}
        </div>

        {isReady && !warning && !offered.length && (
          <span className="flex shrink-0 items-center gap-1.5 text-[13px] font-medium text-success">
            <CircleCheck className="h-4 w-4" />
            {cardTexts.ready}
          </span>
        )}
        {cancellable && (
          <Button variant="ghost" data-testid={`cancel-${state.id}`} onClick={onCancel}>
            {cardTexts.cancel}
          </Button>
        )}
        {error && (
          <Button disabled={disabled} data-testid={`retry-${state.id}`} onClick={() => onAction("install")}>
            {cardTexts.retry}
          </Button>
        )}
        {!stacked && direct.map((action) => renderAction(action, true))}
      </div>

      {isReady && extra}

      {stacked && (
        <div className="mt-2 flex flex-wrap items-center gap-2">
          {stores.length > 0 && <span className="text-xs text-muted-foreground">{cardTexts.storePrefix}</span>}
          {stores.map((action) => renderAction(action, true))}
          {stores.length > 0 && direct.length > 0 && <span className="mx-1 h-4 w-px bg-white/15" />}
          {direct.map((action) => renderAction(action, stores.length === 0))}
        </div>
      )}
    </section>
  );
}
