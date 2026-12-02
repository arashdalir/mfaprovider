import { useEffect, useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

/** The sync targets this device has joined, the default first; empty until known or while sync is off. */
export function useSyncTargets(): SyncTargetView[] {
  const api = useApi();
  const [targets, setTargets] = useState<SyncTargetView[]>([]);

  useEffect(() => {
    let current = true;
    api.syncStatus().then(
      (status) => {
        if (current) {
          setTargets(status.targets);
        }
      },
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [api]);

  return targets;
}
