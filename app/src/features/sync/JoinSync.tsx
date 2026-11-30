import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { SYNC_PASSWORD_NAME, SYNC_SECRET_NAME } from "@/features/credentials/credential-names";
import { useApi } from "@/ipc/api-context";
import type { SyncJoinPreview } from "@/ipc/generated/SyncJoinPreview";

import { ChooseSyncFile } from "./ChooseSyncFile";
import { ChosenFile } from "./ChosenFile";
import { Problem } from "./Problem";
import { runRound, type RoundReport } from "./round-report";
import { useAttempt } from "./useAttempt";
import { useDropPendingSyncOnLeave } from "./useDropPendingSyncOnLeave";

/**
 * Another device: the existing file, the secret, the sync password, then a preview. The secret
 * and the password are separate forms so that password managers keep them apart (ADR-0021).
 */
export function JoinSync({
  onJoined,
  onCancel,
}: {
  onJoined: (firstRound: RoundReport) => void;
  onCancel: () => void;
}) {
  const [file, setFile] = useState<string | null>(null);
  const [secret, setSecret] = useState<string | null>(null);
  const [preview, setPreview] = useState<SyncJoinPreview | null>(null);
  useDropPendingSyncOnLeave();

  function step() {
    if (preview !== null) {
      return <JoinPreviewStep preview={preview} onJoined={onJoined} />;
    }
    if (secret === null) {
      return <SyncSecretForm onSubmit={setSecret} />;
    }
    return (
      <OpenSyncFileForm
        secret={secret}
        onOpened={(found) => {
          setSecret(null);
          setPreview(found);
        }}
        onChangeSecret={() => setSecret(null)}
      />
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {file === null ? (
        <ChooseSyncFile purpose="open" label="Choose the sync file…" onChosen={setFile} />
      ) : (
        <>
          <ChosenFile file={file} />
          {step()}
        </>
      )}
      <Button variant="outline" className="self-start" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}

function SyncSecretForm({ onSubmit }: { onSubmit: (secret: string) => void }) {
  const [secret, setSecret] = useState("");

  function submit(event: FormEvent) {
    event.preventDefault();
    onSubmit(secret);
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <p className="text-sm text-muted-foreground">
        Type the sync secret from your recovery sheet. A device that has joined can also show it.
      </p>
      <CredentialName name={SYNC_SECRET_NAME} />
      <Label htmlFor="sync-secret">Sync secret</Label>
      <PasswordInput
        id="sync-secret"
        name="sync-secret"
        autoComplete="current-password"
        autoFocus
        value={secret}
        onChange={(event) => setSecret(event.target.value)}
      />
      <Button type="submit" className="self-start" disabled={secret === ""}>
        Continue
      </Button>
    </form>
  );
}

function OpenSyncFileForm({
  secret,
  onOpened,
  onChangeSecret,
}: {
  secret: string;
  onOpened: (preview: SyncJoinPreview) => void;
  onChangeSecret: () => void;
}) {
  const api = useApi();
  const [password, setPassword] = useState("");
  const { busy, problem, attempt } = useAttempt();

  function submit(event: FormEvent) {
    event.preventDefault();
    void attempt(async () => onOpened(await api.syncPreviewJoin(secret, password)));
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <CredentialName name={SYNC_PASSWORD_NAME} />
      <Label htmlFor="join-sync-password">Sync password</Label>
      <PasswordInput
        id="join-sync-password"
        name="sync-password"
        autoComplete="current-password"
        autoFocus
        value={password}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <Problem text={problem} />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={busy || password === ""}>
          {busy ? "Opening… this takes a few seconds" : "Open the file"}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={onChangeSecret}>
          Change the sync secret
        </Button>
      </div>
    </form>
  );
}

function JoinPreviewStep({
  preview: { added, duplicates, removed },
  onJoined,
}: {
  preview: SyncJoinPreview;
  onJoined: (firstRound: RoundReport) => void;
}) {
  const api = useApi();
  const { busy, problem, attempt } = useAttempt();

  const join = () =>
    attempt(async () => {
      await api.syncFinishJoin();
      onJoined(await runRound(api));
    });

  return (
    <>
      <ul className="text-sm">
        <li>Accounts added to this device: {added}</li>
        {duplicates > 0 && <li>Already here and not doubled: {duplicates}</li>}
        {removed > 0 && (
          <li className="text-destructive">
            Removed here because they were deleted on another device: {removed}
          </li>
        )}
      </ul>
      <p className="text-sm text-muted-foreground">
        Accounts only this device has are added to the file. This device keeps its own password.
      </p>
      <Problem text={problem} />
      <Button className="self-start" disabled={busy} onClick={() => void join()}>
        Join
      </Button>
    </>
  );
}
