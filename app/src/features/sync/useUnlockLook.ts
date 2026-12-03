import { useEffect, useState } from "react";

import { useApi, type VaultApi } from "@/ipc/api-context";

/** How long one source may take to answer before it is left to the next round. */
export const LOOK_LIMIT_MS = 8_000;

/**
 * Looks at every sync source once after unlocking, without holding anything up, and merges
 * only if one has changes. True once changes from another device have been merged.
 */
export function useUnlockLook(): boolean {
  const api = useApi();
  const [arrived, setArrived] = useState(false);

  useEffect(() => {
    let current = true;
    void mergeWaiting(api).then(
      (merged) => current && setArrived(merged),
      // A failed round shows on the sync icon.
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [api]);

  return arrived;
}

async function mergeWaiting(api: VaultApi): Promise<boolean> {
  const { targets } = await api.syncStatus();
  const answers = await Promise.all(targets.map((target) => hasChanges(api, target.id)));
  const changed = targets.filter((_, index) => answers[index]).map((target) => target.id);
  if (changed.length === 0) {
    return false;
  }
  const round = await api.syncNow();
  const failed = new Set(round.failed.map((failure) => failure.target));
  return changed.some((id) => !failed.has(id));
}

async function hasChanges(api: VaultApi, target: string): Promise<boolean> {
  let timer: number | undefined;
  const timeout = new Promise<boolean>((resolve) => {
    timer = window.setTimeout(() => resolve(false), LOOK_LIMIT_MS);
  });
  try {
    return await Promise.race([api.syncLook(target).catch(() => false), timeout]);
  } finally {
    window.clearTimeout(timer);
  }
}
