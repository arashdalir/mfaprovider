import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { SyncFilePurpose } from "@/ipc/generated/SyncFilePurpose";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

/**
 * Opens the app's own file dialog (on a phone, the system's file picker, which covers the app
 * for a moment, ADR-0017). The page only learns a name to show (ADR-0026, ADR-0029).
 */
export function ChooseSyncFile({
  purpose,
  label,
  onChosen,
}: {
  purpose: SyncFilePurpose;
  label: string;
  onChosen: (file: string) => void;
}) {
  const api = useApi();
  const { busy, problem, attempt } = useAttempt();

  const choose = () =>
    attempt(async () => {
      await api.expectSystemScreen();
      const file = await api.chooseSyncFile(purpose);
      if (file !== null) {
        onChosen(file);
      }
    });

  return (
    <>
      <Button className="self-start" disabled={busy} onClick={() => void choose()}>
        {label}
      </Button>
      <Problem text={problem} />
    </>
  );
}
