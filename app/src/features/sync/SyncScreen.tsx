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

const REFRESH_MS = 5_000;

type Flow = "turn-on" | "join";
type Start = (flow: Flow) => void;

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
      return (
        <TurnOnSync
          onDone={() => finishFlow(null)}
          onCancel={leaveFlow}
          onJoin={() => setFlow("join")}
        />
      );
    }
    if (flow === "join") {
      return <JoinSync onJoined={finishFlow} onCancel={leaveFlow} />;
    }
    if (status === null) {
      return null;
    }
    return status.targets.length === 0 ? (
      <SyncOff onStart={setFlow} />
    ) : (
      <SyncOverview
        targets={status.targets}
        auto={status.auto}
        firstReport={firstReport}
        onAdd={() => setFlow("turn-on")}
        onChanged={() => {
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

function SyncOff({ onStart }: { onStart: Start }) {
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm">
        Sync is off. Your devices can share one encrypted file, which your own cloud app or another
        tool carries between them.
      </p>
      <Button className="self-start" onClick={() => onStart("turn-on")}>
        Turn on sync…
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
    // Rounds run by themselves, so what the screen says is looked at again.
    const timer = window.setInterval(() => void refresh(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  return { status, problem, refresh };
}
