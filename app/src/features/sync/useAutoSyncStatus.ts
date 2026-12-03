import { useEffect, useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { SyncStatusView } from "@/ipc/generated/SyncStatusView";

const REFRESH_MS = 5_000;

/** The sync status, looked at again every few seconds, because rounds run by themselves. */
export function useAutoSyncStatus(): SyncStatusView | null {
  const api = useApi();
  const [status, setStatus] = useState<SyncStatusView | null>(null);

  useEffect(() => {
    let current = true;
    const look = () =>
      api.syncStatus().then(
        (found) => current && setStatus(found),
        () => undefined,
      );
    void look();
    const timer = window.setInterval(() => void look(), REFRESH_MS);
    return () => {
      current = false;
      window.clearInterval(timer);
    };
  }, [api]);

  return status;
}
