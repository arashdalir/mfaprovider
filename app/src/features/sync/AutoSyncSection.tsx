import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";

import { Problem } from "./Problem";
import {
  AUTO_SYNC_INTERVALS_MINUTES,
  lastSyncedText,
  attentionOf,
} from "./auto-status";
import { warningsOf } from "./round-report";

/** The device's automatic sync setting, and how the rounds have gone since unlock. */
export function AutoSyncSection({
  auto,
  onChanged,
}: {
  auto: AutoSyncView;
  onChanged: () => void;
}) {
  const api = useApi();
  const [problem, setProblem] = useState<string | null>(null);

  async function change(enabled: boolean, minutes: number) {
    try {
      await api.setAutoSync(enabled, minutes);
      setProblem(null);
      onChanged();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  async function warningsSeen() {
    await api.syncWarningsSeen().catch(() => undefined);
    onChanged();
  }

  const warnings = warningsOf({
    older_than_seen: auto.older_than_seen,
    old_password_returned: auto.old_password_returned,
  });

  return (
    <div className="flex flex-col gap-2">
      <label className="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          className="size-4 accent-primary"
          checked={auto.enabled}
          onChange={(event) => void change(event.target.checked, auto.interval_minutes)}
        />
        Sync automatically on this device
      </label>
      <div className="flex items-center gap-2">
        <Label htmlFor="sync-interval" className="text-sm">
          Look for changes from other devices every
        </Label>
        <select
          id="sync-interval"
          className="rounded-md border bg-background px-2 py-1 text-sm"
          disabled={!auto.enabled}
          value={auto.interval_minutes}
          onChange={(event) => void change(auto.enabled, Number(event.target.value))}
        >
          {AUTO_SYNC_INTERVALS_MINUTES.map((minutes) => (
            <option key={minutes} value={minutes}>
              {minutes === 1 ? "minute" : `${minutes} minutes`}
            </option>
          ))}
        </select>
      </div>
      <p className="text-sm text-muted-foreground">
        Sync runs while the vault is unlocked: a few seconds after a change, when you unlock or
        come back to the app, and at that interval. A locked vault cannot sync.
      </p>
      <p className="text-sm">{lastSyncedText(auto)}</p>
      {auto.needs_attention && (
        <p className="text-sm text-muted-foreground">{attentionOf(auto).text}</p>
      )}
      <Problem text={problem} />
      {warnings.map((warning) => (
        <Problem key={warning} text={warning} />
      ))}
      {warnings.length > 0 && (
        <Button variant="outline" className="self-start" onClick={() => void warningsSeen()}>
          I have seen this
        </Button>
      )}
    </div>
  );
}
