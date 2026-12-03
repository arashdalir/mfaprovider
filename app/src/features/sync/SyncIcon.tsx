import { CircleAlert, RefreshCw, RefreshCwOff, TriangleAlert } from "lucide-react";

import { Button } from "@/components/ui/button";
import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";

import { attentionOf, type AttentionKind } from "./auto-status";

const LOOKS: Record<AttentionKind, { icon: typeof RefreshCw; color: string }> = {
  error: { icon: CircleAlert, color: "text-destructive" },
  warning: { icon: TriangleAlert, color: "text-amber-600 dark:text-amber-400" },
  off: { icon: RefreshCwOff, color: "" },
  pending: { icon: RefreshCw, color: "" },
};

/** The top-bar icon that tells the device is out of step: its look says whether it is an error, a warning or only waiting. */
export function SyncIcon({ auto, onOpen }: { auto: AutoSyncView; onOpen: () => void }) {
  const { kind, text } = attentionOf(auto);
  const { icon: Icon, color } = LOOKS[kind];
  return (
    <Button
      variant="outline"
      size="icon"
      className="ml-auto"
      aria-label={`Sync needs attention: ${text}`}
      title={text}
      onClick={onOpen}
    >
      <Icon className={color} />
    </Button>
  );
}
