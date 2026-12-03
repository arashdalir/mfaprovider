import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeCode } from "@/ipc/error-message";
import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { AutoSyncSection } from "./AutoSyncSection";
import { Problem } from "./Problem";
import { runRound, warningsOf, whatHappened, type RoundReport } from "./round-report";
import { TargetCard } from "./TargetCard";

/** What there is to do while sync is on: every target, and adding another. */
export function SyncOverview({
  targets,
  auto,
  firstReport,
  onChanged,
  onAdd,
}: {
  targets: SyncTargetView[];
  auto: AutoSyncView;
  firstReport: RoundReport | null;
  onChanged: () => void;
  onAdd: () => void;
}) {
  const api = useApi();
  const [report, setReport] = useState(firstReport);
  const [busy, setBusy] = useState(false);

  async function syncNow() {
    setBusy(true);
    setReport(null);
    setReport(await runRound(api));
    setBusy(false);
  }

  return (
    <div className="flex flex-col gap-4">
      <p className="text-sm">{targets.length === 1 ? "Sync is on." : "Sync is on, in several places."}</p>
      <AutoSyncSection auto={auto} onChanged={onChanged} />
      <Button className="self-start" disabled={busy} onClick={() => void syncNow()}>
        {busy ? "Syncing…" : "Sync now"}
      </Button>
      <Report report={report} />
      {targets.map((target) => (
        <TargetCard
          key={target.id}
          target={target}
          canChooseDefault={targets.length > 1}
          onChanged={onChanged}
        />
      ))}
      <p className="text-sm text-muted-foreground">
        A folder can be kept in any of these, and an account outside folders follows the default.
        Pick where a folder is kept when you edit it.
      </p>
      <Button variant="outline" className="self-start" onClick={onAdd}>
        Add another sync…
      </Button>
    </div>
  );
}

function Report({ report }: { report: RoundReport | null }) {
  return (
    <>
      <p role="status" className="text-sm">
        {report?.kind === "done" && whatHappened(report.round)}
      </p>
      {report?.kind === "done" &&
        report.round.failed.map((failure) => (
          <Problem
            key={failure.target}
            text={`${failure.name} could not be synced. ${describeCode(failure.code)}`}
          />
        ))}
      {report?.kind === "done" &&
        warningsOf(report.round).map((warning) => <Problem key={warning} text={warning} />)}
      {report?.kind === "failed" && <Problem text={report.problem} />}
    </>
  );
}
