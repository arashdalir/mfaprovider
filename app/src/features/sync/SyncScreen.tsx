import { useCallback, useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncStatusView } from "@/ipc/generated/SyncStatusView";
import { useBack } from "@/lib/use-back";

import { JoinSync } from "./JoinSync";
import { Problem } from "./Problem";
import type { RoundReport } from "./round-report";
import { SyncOverview } from "./SyncOverview";
import { TurnOnSync } from "./TurnOnSync";

type Flow = "turn-on" | "join";

export function SyncScreen({ onClose }: { onClose: () => void }) {
  const { status, problem, refresh } = useSyncStatus();
  const [flow, setFlow] = useState<Flow | null>(null);
  const [firstReport, setFirstReport] = useState<RoundReport | null>(null);
  const leaveFlow = () => setFlow(null);
  useBack(flow === null ? null : leaveFlow);

  function finishFlow(report: RoundReport | null) {
    setFirstReport(report);
    // Left only once the new status is in, so the old one never shows in between.
    void refresh().then(leaveFlow);
  }

  function content() {
    if (flow === "turn-on") {
      return <TurnOnSync onDone={() => finishFlow(null)} onCancel={leaveFlow} />;
    }
    if (flow === "join") {
      return <JoinSync onJoined={finishFlow} onCancel={leaveFlow} />;
    }
    if (status === null) {
      return null;
    }
    return status.location === null ? (
      <SyncOff onStart={setFlow} />
    ) : (
      <SyncOverview
        location={status.location}
        firstReport={firstReport}
        onTurnedOff={() => {
          setFirstReport(null);
          void refresh();
        }}
      />
    );
  }

  return (
    <section aria-label="Sync" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Sync</h2>
      <Problem text={problem} />
      {content()}
      {flow === null && (
        <Button variant="outline" className="self-start" onClick={onClose}>
          Done
        </Button>
      )}
    </section>
  );
}

function SyncOff({ onStart }: { onStart: (flow: Flow) => void }) {
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm">
        Sync is off. Your devices can share one encrypted file, which your own cloud app or another
        tool carries between them.
      </p>
      <Button className="self-start" onClick={() => onStart("turn-on")}>
        Turn on sync…
      </Button>
      <Button variant="outline" className="self-start" onClick={() => onStart("join")}>
        Join a sync file…
      </Button>
    </div>
  );
}

function useSyncStatus() {
  const api = useApi();
  const [status, setStatus] = useState<SyncStatusView | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const refresh = useCallback(
    () =>
      api.syncStatus().then(
        (found) => {
          setStatus(found);
          setProblem(null);
        },
        (error: unknown) => setProblem(describeError(error)),
      ),
    [api],
  );

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return { status, problem, refresh };
}
