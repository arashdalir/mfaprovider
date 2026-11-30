import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";

import { DevicePasswordForm } from "./DevicePasswordForm";

export function TurnOffSync({ onTurnedOff }: { onTurnedOff: () => void }) {
  const api = useApi();
  const [asking, setAsking] = useState(false);

  if (!asking) {
    return (
      <Button variant="outline" className="self-start" onClick={() => setAsking(true)}>
        Turn off sync…
      </Button>
    );
  }
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <p className="text-sm">
        Your accounts stay on this device. The sync file is not deleted, and your other devices keep
        using it.
      </p>
      <DevicePasswordForm
        action="Turn off"
        onCancel={() => setAsking(false)}
        onSubmit={async (password) => {
          await api.syncTurnOff(password);
          onTurnedOff();
        }}
      />
    </div>
  );
}
