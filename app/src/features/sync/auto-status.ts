import { describeCode } from "@/ipc/error-message";
import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";

export const AUTO_SYNC_INTERVALS_MINUTES = [1, 5, 15, 30] as const;

export function timeOfDay(unixMs: number): string {
  return new Date(unixMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

export type AttentionKind = "error" | "warning" | "off" | "pending";

export interface Attention {
  kind: AttentionKind;
  text: string;
}

/** What the icon says: the most urgent thing first (an error, then a warning, then the rest). */
export function attentionOf(auto: AutoSyncView): Attention {
  if (auto.problem) {
    return {
      kind: "error",
      text: `Sync has not worked since ${timeOfDay(auto.problem.since_ms)}. ${describeCode(auto.problem.code)}`,
    };
  }
  if (auto.older_than_seen || auto.old_password_returned) {
    return {
      kind: "warning",
      text: "A sync warning has not been read yet. Open the Sync screen to read it.",
    };
  }
  if (!auto.enabled) {
    return {
      kind: "off",
      text: "Automatic sync is off on this device. Changes are only synced when you press Sync now.",
    };
  }
  return { kind: "pending", text: "Changes on this device are not synced yet." };
}

export function lastSyncedText(auto: AutoSyncView): string {
  return auto.last_good_ms === null
    ? "Not synced since this device was unlocked."
    : `Last synced at ${timeOfDay(auto.last_good_ms)}.`;
}
