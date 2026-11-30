import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { useApi } from "@/ipc/api-context";
import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";

import { ChooseSyncFile } from "./ChooseSyncFile";
import { ChosenFile } from "./ChosenFile";
import { NewSyncPasswordForm } from "./NewSyncPasswordForm";
import { Problem } from "./Problem";
import { SyncSecretSheet } from "./SyncSecretSheet";
import { useAttempt } from "./useAttempt";
import { useDropPendingSyncOnLeave } from "./useDropPendingSyncOnLeave";

/** The first device: a new file, a sync password, and the secret to keep. */
export function TurnOnSync({ onDone, onCancel }: { onDone: () => void; onCancel: () => void }) {
  const api = useApi();
  const [file, setFile] = useState<string | null>(null);
  const [secret, setSecret] = useState<RevealedSyncSecret | null>(null);
  useDropPendingSyncOnLeave();

  function step() {
    if (file === null) {
      return (
        <>
          <p className="text-sm">
            Pick a folder that your cloud app, or another tool, carries to your other devices.
          </p>
          <ChooseSyncFile purpose="create" label="Choose where to keep the file…" onChosen={setFile} />
        </>
      );
    }
    return (
      <>
        <ChosenFile file={file} />
        {secret === null ? (
          <NewSyncPasswordForm
            onSubmit={async (password) => setSecret(await api.syncBeginTurnOn(password))}
          />
        ) : (
          <SaveRecoverySheet secret={secret} onDone={onDone} />
        )}
      </>
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {step()}
      <Button variant="outline" className="self-start" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}

function SaveRecoverySheet({
  secret,
  onDone,
}: {
  secret: RevealedSyncSecret;
  onDone: () => void;
}) {
  const api = useApi();
  const [saved, setSaved] = useState(false);
  const { busy, problem, attempt } = useAttempt();

  const finish = () =>
    attempt(async () => {
      await api.syncFinishTurnOn();
      onDone();
    });

  return (
    <>
      <p className="text-sm">
        This is your sync secret. Write it down now, as your recovery sheet. Sync is not on yet.
      </p>
      <SyncSecretSheet secret={secret} />
      <p className="text-sm text-muted-foreground">
        If the app locks before you turn sync on, for example because you minimise it, start again:
        you will get a new secret, and this one is no use.
      </p>
      <div className="flex items-center gap-2">
        <input
          id="sync-secret-saved"
          type="checkbox"
          checked={saved}
          onChange={(event) => setSaved(event.target.checked)}
        />
        <Label htmlFor="sync-secret-saved">I have saved the sync secret</Label>
      </div>
      <Problem text={problem} />
      <Button className="self-start" disabled={!saved || busy} onClick={() => void finish()}>
        Turn on sync
      </Button>
    </>
  );
}
