import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { PasswordStrengthMeter } from "@/components/PasswordStrengthMeter";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { SYNC_PASSWORD_NAME } from "@/features/credentials/credential-names";
import { newSyncPasswordProblem } from "@/features/session/password-rules";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

export function NewSyncPasswordForm({
  onSubmit,
}: {
  onSubmit: (password: string) => Promise<void>;
}) {
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const { busy, problem, setProblem, attempt } = useAttempt();

  function submit(event: FormEvent) {
    event.preventDefault();
    const found = newSyncPasswordProblem(password, confirmation);
    setProblem(found);
    if (!found) {
      void attempt(() => onSubmit(password));
    }
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <p className="text-sm text-muted-foreground">
        Choose a sync password: a long passphrase you use nowhere else. Another device needs it to
        join, together with a secret the app makes next. Aim for "Strong".
      </p>
      <CredentialName name={SYNC_PASSWORD_NAME} />
      <Label htmlFor="sync-password">Sync password</Label>
      <PasswordInput
        id="sync-password"
        name="sync-password"
        autoComplete="new-password"
        autoFocus
        value={password}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <PasswordStrengthMeter password={password} />
      <Label htmlFor="repeat-sync-password">Repeat sync password</Label>
      <PasswordInput
        id="repeat-sync-password"
        name="repeat-sync-password"
        autoComplete="new-password"
        value={confirmation}
        disabled={busy}
        onChange={(event) => setConfirmation(event.target.value)}
      />
      <Problem text={problem} />
      <Button type="submit" className="self-start" disabled={busy || password === ""}>
        {busy ? "Preparing… this takes a few seconds" : "Continue"}
      </Button>
    </form>
  );
}
