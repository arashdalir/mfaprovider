import { useId, useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { devicePasswordName } from "@/features/credentials/credential-names";

import { Problem } from "./Problem";
import { useAttempt } from "./useAttempt";

/** Asks for the device password again before something that changes or reveals sync (ADR-0020). */
export function DevicePasswordForm({
  action,
  onSubmit,
  onCancel,
}: {
  action: string;
  onSubmit: (password: string) => Promise<void>;
  onCancel: () => void;
}) {
  const id = useId();
  const [password, setPassword] = useState("");
  const { busy, problem, attempt } = useAttempt();

  function submit(event: FormEvent) {
    event.preventDefault();
    void attempt(() => onSubmit(password)).then(() => setPassword(""));
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <CredentialName name={devicePasswordName()} />
      <Label htmlFor={id}>Device password</Label>
      <PasswordInput
        id={id}
        name="device-password"
        autoComplete="current-password"
        autoFocus
        value={password}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <Problem text={problem} />
      <div className="flex gap-2">
        <Button type="submit" disabled={busy || password === ""}>
          {action}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
