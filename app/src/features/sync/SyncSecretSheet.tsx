import { useState } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { CredentialName } from "@/features/credentials/CredentialName";
import { SYNC_SECRET_NAME } from "@/features/credentials/credential-names";
import { useApi } from "@/ipc/api-context";
import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";
import { svgSource } from "@/lib/svg-source";

/** What the recovery sheet holds: the sync secret, as text and as a QR code. */
export function SyncSecretSheet({ secret }: { secret: RevealedSyncSecret }) {
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <code aria-label="Sync secret" className="break-all font-mono text-lg">
        {secret.sync_secret_text}
      </code>
      {secret.qr_svg !== null && (
        <img
          alt="QR code of the sync secret"
          src={svgSource(secret.qr_svg)}
          className="size-56 self-center rounded-md bg-white"
        />
      )}
      <SaveInPasswordManager secret={secret.sync_secret_text} />
      <p className="text-sm text-muted-foreground">
        It holds no password. Keep it offline and apart from the sync password. If you lose all your
        devices and this secret, nobody can open the sync file.
      </p>
    </div>
  );
}

/**
 * A form of its own that holds only the secret, so a password manager can offer to save it under
 * its own name (ADR-0021). Sending it removes the form: that is when managers decide to ask.
 * The manager's own screen may cover the app, which must not lock it (ADR-0028).
 */
function SaveInPasswordManager({ secret }: { secret: string }) {
  const api = useApi();
  const [sent, setSent] = useState(false);

  if (sent) {
    return (
      <p className="text-sm text-muted-foreground">
        Sent to your password manager, if it offered to save.
      </p>
    );
  }
  return (
    <form
      className="flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        void api.expectSystemScreen().finally(() => setSent(true));
      }}
    >
      <CredentialName name={SYNC_SECRET_NAME} />
      <PasswordInput
        name="sync-secret"
        autoComplete="new-password"
        aria-label="Sync secret, for your password manager"
        value={secret}
        onChange={() => undefined}
      />
      <Button type="submit" variant="outline" className="self-start">
        Save in my password manager
      </Button>
    </form>
  );
}
