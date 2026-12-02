import { ChevronDown, ChevronUp, Eye, EyeOff, GripVertical, Pencil } from "lucide-react";
import { useEffect, useState } from "react";

import { CARD_CLASS, CARD_TITLE_CLASS, COMPACT_CARD_CLASS, ItemBadge } from "@/components/ItemCard";
import { Button } from "@/components/ui/button";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import type { EntryView } from "@/ipc/client";

import type { GripHandlers } from "./drag";
import type { StartWith } from "./EntryForm";
import { formatCode } from "./format";

const LOW_SECONDS = 5;
export const REVEAL_SECONDS = 30;
const TOGGLE_WIDTH = "w-20";
const MASKED_CODE = "••• •••";

/** A revealed code hides itself again after `REVEAL_SECONDS`. */
function useReveal() {
  const [revealed, setRevealed] = useState(false);
  useEffect(() => {
    if (!revealed) return;
    const timer = window.setTimeout(() => setRevealed(false), REVEAL_SECONDS * 1000);
    return () => window.clearTimeout(timer);
  }, [revealed]);
  return { revealed, show: () => setRevealed(true), hide: () => setRevealed(false) };
}

export interface EntryRowProps {
  entry: EntryView;
  /** The folder the account is in, named in search results where folders are not shown. */
  folderName?: string;
  /** When true the code stays masked until the user presses Show. */
  hideCodes: boolean;
  /** A half-width card: the code sits on its own line and the order arrows are left out. */
  compact?: boolean;
  onCopy: (code: string) => void;
  onNextCode: () => void;
  /** Opens the account's editor, optionally at one of its actions. */
  onEdit: (startWith?: StartWith) => void;
  /** Absent while the list is filtered, when moving would be ambiguous. */
  onMoveUp?: () => void;
  onMoveDown?: () => void;
  /** Absent while the list is filtered; lets the account be dragged onto a folder. */
  grip?: GripHandlers;
  /** Present while accounts are being selected: shows a checkbox instead of the grip. */
  selection?: { selected: boolean; onToggle: () => void };
  /** Starts selecting, with this account chosen. */
  onSelect?: () => void;
  /** Present for an account that is in a folder. */
  onMoveOut?: () => void;
}

export function EntryRow({
  entry,
  folderName,
  hideCodes,
  compact = false,
  onCopy,
  onNextCode,
  onEdit,
  onMoveUp,
  onMoveDown,
  grip,
  selection,
  onSelect,
  onMoveOut,
}: EntryRowProps) {
  const title = `${entry.issuer} · ${entry.account}`;
  const reveal = useReveal();
  const masked = hideCodes && !reveal.revealed;
  const toggle = hideCodes ? (masked ? reveal.show : reveal.hide) : undefined;
  const codeArea = (
    <CodeArea
      entry={entry}
      title={title}
      masked={masked}
      compact={compact}
      onToggle={toggle}
      onCopy={onCopy}
      onNextCode={onNextCode}
    />
  );
  return (
    <ContextMenu>
      <ContextMenuTrigger
        render={<li className={compact ? COMPACT_CARD_CLASS : CARD_CLASS} />}
      >
        {selection && (
          <input
            type="checkbox"
            aria-label={`Select ${title}`}
            className="size-5 shrink-0 accent-primary"
            checked={selection.selected}
            onChange={selection.onToggle}
          />
        )}
        {grip && !selection && (
          <button
            type="button"
            aria-label={`Drag ${title} into a folder`}
            className="-ml-1 flex size-8 shrink-0 cursor-grab touch-none items-center justify-center rounded-md text-muted-foreground active:cursor-grabbing"
            {...grip}
          >
            <GripVertical className="size-5" />
          </button>
        )}
        <ItemBadge>{entry.issuer.trim().charAt(0).toUpperCase() || "?"}</ItemBadge>
        <div className="min-w-0 flex-1">
          <p className={CARD_TITLE_CLASS}>{title}</p>
          {folderName !== undefined && (
            <p className="truncate text-xs text-muted-foreground">In {folderName}</p>
          )}
          {!compact && codeArea}
        </div>
        <Button variant="ghost" size="icon" aria-label={`Edit ${title}`} onClick={() => onEdit()}>
          <Pencil />
        </Button>
        {compact && <div className="w-full">{codeArea}</div>}
        {!compact && (
        <div className="flex flex-col">
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Move ${title} up`}
            disabled={!onMoveUp}
            onClick={onMoveUp}
          >
            <ChevronUp />
          </Button>
          <Button
            variant="ghost"
            size="icon-xs"
            aria-label={`Move ${title} down`}
            disabled={!onMoveDown}
            onClick={onMoveDown}
          >
            <ChevronDown />
          </Button>
        </div>
        )}
      </ContextMenuTrigger>
      <EntryMenu
        entry={entry}
        masked={masked}
        onToggle={toggle}
        onCopy={onCopy}
        onNextCode={onNextCode}
        onEdit={onEdit}
        onSelect={onSelect}
        onMoveOut={onMoveOut}
      />
    </ContextMenu>
  );
}

type CodeActions = Pick<EntryRowProps, "entry" | "onCopy" | "onNextCode"> & {
  masked: boolean;
  /** Absent when codes are always shown. */
  onToggle?: () => void;
};

function EntryMenu({
  entry,
  masked,
  onToggle,
  onCopy,
  onNextCode,
  onEdit,
  onSelect,
  onMoveOut,
}: CodeActions & Pick<EntryRowProps, "onEdit" | "onSelect" | "onMoveOut">) {
  const { code } = entry;
  return (
    <ContextMenuContent>
      {code.state === "ready" && (
        <>
          <ContextMenuItem onClick={() => onCopy(code.text)}>Copy code</ContextMenuItem>
          {onToggle && (
            <ContextMenuItem onClick={onToggle}>{masked ? "Show code" : "Hide code"}</ContextMenuItem>
          )}
          {code.period_seconds === null && (
            <ContextMenuItem onClick={onNextCode}>Next code</ContextMenuItem>
          )}
        </>
      )}
      {onMoveOut && <ContextMenuItem onClick={onMoveOut}>Move out of folder</ContextMenuItem>}
      {onSelect && <ContextMenuItem onClick={onSelect}>Select</ContextMenuItem>}
      <ContextMenuItem onClick={() => onEdit()}>Edit…</ContextMenuItem>
      <ContextMenuItem onClick={() => onEdit("reveal")}>Show secret key…</ContextMenuItem>
      <ContextMenuItem destructive onClick={() => onEdit("delete")}>
        Delete…
      </ContextMenuItem>
    </ContextMenuContent>
  );
}

function CodeArea({
  entry,
  title,
  masked,
  compact,
  onToggle,
  onCopy,
  onNextCode,
}: CodeActions & { title: string; compact: boolean }) {
  const { code } = entry;
  if (code.state === "unsupported") {
    return (
      <p className="text-sm">
        Unsupported type “{entry.otp_type}” — kept as it is, no code shown.
      </p>
    );
  }
  if (code.state === "failed") {
    return <p className="text-sm text-destructive">This account is set up incorrectly.</p>;
  }
  const remaining = code.seconds_remaining;
  const period = code.period_seconds;
  return (
    <div className={compact ? "flex items-center gap-1" : "flex items-center gap-3"}>
      <Button
        variant="ghost"
        className={compact ? "px-1 font-mono text-lg tracking-wide" : "font-mono text-2xl tracking-wider"}
        aria-label={`Copy code for ${title}`}
        onClick={() => onCopy(code.text)}
      >
        {masked ? MASKED_CODE : formatCode(code.text)}
      </Button>
      {onToggle && (
        <Button
          variant="outline"
          size={compact ? "icon-sm" : "sm"}
          className={compact ? undefined : TOGGLE_WIDTH}
          aria-label={`${masked ? "Show" : "Hide"} code for ${title}`}
          onClick={onToggle}
        >
          {masked ? <Eye /> : <EyeOff />}
          {!compact && (masked ? " Show" : " Hide")}
        </Button>
      )}
      <div className="flex flex-1 justify-end">
        {remaining !== null && period !== null ? (
          <CountdownRing title={title} remaining={remaining} period={period} />
        ) : (
          <Button variant="outline" size="sm" onClick={onNextCode}>
            Next code
          </Button>
        )}
      </div>
    </div>
  );
}

const RING_SIZE = 40;
const RING_STROKE = 4;
const RING_RADIUS = (RING_SIZE - RING_STROKE) / 2;
const RING_LENGTH = 2 * Math.PI * RING_RADIUS;

function CountdownRing({
  title,
  remaining,
  period,
}: {
  title: string;
  remaining: number;
  period: number;
}) {
  const low = remaining <= LOW_SECONDS;
  const center = RING_SIZE / 2;
  return (
    <div
      role="progressbar"
      aria-label={`Time left for ${title}`}
      aria-valuemin={0}
      aria-valuemax={period}
      aria-valuenow={remaining}
      aria-valuetext={`${remaining} seconds`}
      className="relative size-10 shrink-0"
    >
      <svg width={RING_SIZE} height={RING_SIZE} className="-rotate-90" aria-hidden="true">
        <circle
          cx={center}
          cy={center}
          r={RING_RADIUS}
          fill="none"
          strokeWidth={RING_STROKE}
          className="stroke-muted"
        />
        <circle
          cx={center}
          cy={center}
          r={RING_RADIUS}
          fill="none"
          strokeWidth={RING_STROKE}
          strokeLinecap="round"
          strokeDasharray={RING_LENGTH}
          strokeDashoffset={RING_LENGTH * (1 - remaining / period)}
          className={low ? "stroke-destructive" : "stroke-primary"}
        />
      </svg>
      <span
        aria-hidden="true"
        className="absolute inset-0 flex items-center justify-center text-sm tabular-nums"
      >
        {remaining}
      </span>
    </div>
  );
}
