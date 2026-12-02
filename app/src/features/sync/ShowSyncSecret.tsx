import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { DevicePasswordForm } from "./DevicePasswordForm";
import { SyncSecretSheet } from "./SyncSecretSheet";

export const SECRET_VISIBLE_MS = 60_000;

type Phase = { kind: "hidden" } | { kind: "asking" } | { kind: "shown"; secret: RevealedSyncSecret };

/** Shows a sync target's secret again, for another device or a new recovery sheet. */
export function ShowSyncSecret({ target }: { target: SyncTargetView }) {
  const api = useApi();
  const [phase, setPhase] = useState<Phase>({ kind: "hidden" });
  const hide = () => setPhase({ kind: "hidden" });

  const shown = phase.kind === "shown";
  useEffect(() => {
    if (!shown) {
      return;
    }
    const timer = setTimeout(() => setPhase({ kind: "hidden" }), SECRET_VISIBLE_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  switch (phase.kind) {
    case "hidden":
      return (
        <Button
          variant="outline"
          className="self-start"
          aria-label={`Show the sync secret of ${target.name}`}
          onClick={() => setPhase({ kind: "asking" })}
        >
          Show sync secret…
        </Button>
      );
    case "asking":
      return (
        <DevicePasswordForm
          action="Show"
          onCancel={hide}
          onSubmit={async (password) =>
            setPhase({ kind: "shown", secret: await api.syncRevealSecret(target.id, password) })
          }
        />
      );
    case "shown":
      return (
        <div className="flex flex-col gap-2">
          <p className="text-sm">The sync secret (hides itself in a minute):</p>
          <SyncSecretSheet secret={phase.secret} />
          <Button variant="outline" className="self-start" onClick={hide}>
            Hide
          </Button>
        </div>
      );
  }
}
