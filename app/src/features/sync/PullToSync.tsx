import { useState } from "react";

import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncRoundView } from "@/ipc/generated/SyncRoundView";
import { cn } from "@/lib/utils";

import { type AttentionKind, STATE_COLOR } from "./auto-status";

import { usePullToSync } from "./usePullToSync";

interface Message {
  kind: AttentionKind;
  text: string;
}

function outcomeOf(round: SyncRoundView): Message {
  if (round.failed.length > 0) {
    const names = round.failed.map((failure) => failure.name).join(", ");
    return { kind: "error", text: `Could not sync: ${names}.` };
  }
  if (round.older_than_seen || round.old_password_returned) {
    return { kind: "warning", text: "Synced, with a warning. Open the Sync screen to read it." };
  }
  return { kind: "ok", text: "Synced." };
}

/** Syncs when the page is pulled down, and says what the gesture will do and how it went. */
export function PullToSync({ enabled }: { enabled: boolean }) {
  const api = useApi();
  const [running, setRunning] = useState(false);
  const [outcome, setOutcome] = useState<Message | null>(null);

  async function sync() {
    setRunning(true);
    setOutcome(null);
    try {
      setOutcome(outcomeOf(await api.syncNow()));
    } catch (error) {
      setOutcome({ kind: "error", text: describeError(error) });
    }
    setRunning(false);
  }

  const pull = usePullToSync(() => void sync(), enabled && !running);
  const message: Message | null = running
    ? { kind: "pending", text: "Syncing…" }
    : pull === "ready"
      ? { kind: "pending", text: "Release to sync" }
      : pull === "pulling"
        ? { kind: "pending", text: "Pull down to sync" }
        : outcome;

  if (message === null) return null;
  return (
    <p aria-live="polite" className={cn("text-center text-sm font-bold", STATE_COLOR[message.kind])}>
      {message.text}
    </p>
  );
}
