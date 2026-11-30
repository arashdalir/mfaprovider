import { useEffect } from "react";

import { useApi } from "@/ipc/api-context";

/** Whatever a flow started and did not confirm is dropped when the flow goes away. */
export function useDropPendingSyncOnLeave() {
  const api = useApi();
  useEffect(
    () => () => {
      void api.syncCancel().catch(() => undefined);
    },
    [api],
  );
}
