import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";

import { ChosenFile } from "./ChosenFile";
import { Problem } from "./Problem";
import { runRound, warningsOf, whatHappened, type RoundReport } from "./round-report";
import { ShowSyncSecret } from "./ShowSyncSecret";
import { TurnOffSync } from "./TurnOffSync";

/** What there is to do while sync is on. */
export function SyncOverview({
  location,
  firstReport,
  onTurnedOff,
}: {
  location: string;
  firstReport: RoundReport | null;
  onTurnedOff: () => void;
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
      <p className="text-sm">Sync is on.</p>
      <ChosenFile file={location} />
      <p className="text-sm text-muted-foreground">
        Sync does not run by itself yet. Press "Sync now" after changes, here and on your other
        devices.
      </p>
      <Button className="self-start" disabled={busy} onClick={() => void syncNow()}>
        {busy ? "Syncing…" : "Sync now"}
      </Button>
      <Report report={report} />
      <ShowSyncSecret />
      <TurnOffSync onTurnedOff={onTurnedOff} />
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
        warningsOf(report.round).map((warning) => <Problem key={warning} text={warning} />)}
      {report?.kind === "failed" && <Problem text={report.problem} />}
    </>
  );
}
