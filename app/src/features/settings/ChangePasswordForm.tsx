import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { PasswordStrengthMeter } from "@/components/PasswordStrengthMeter";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { devicePasswordName } from "@/features/credentials/credential-names";
import { newPasswordProblem } from "@/features/session/password-rules";
import { useApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import type { PasswordChangeView } from "@/ipc/generated/PasswordChangeView";
import { describeError } from "@/ipc/error-message";

const CHANGED = "Device password changed.";
const BIOMETRIC_OFF =
  "Unlock with fingerprint or face is now off. Turn it on again to keep using it.";

/** The settings entry that sets a new device password. */
export function ChangeDevicePassword({ onChanged }: { onChanged?: () => void }) {
  const [open, setOpen] = useState(false);
  const [outcome, setOutcome] = useState<PasswordChangeView | null>(null);

  return (
    <div className="flex flex-col gap-2">
      {open ? (
        <ChangePasswordForm
          onCancel={() => setOpen(false)}
          onChanged={(change) => {
            setOpen(false);
            setOutcome(change);
            onChanged?.();
          }}
        />
      ) : (
        <Button
          type="button"
          variant="outline"
          className="self-start"
          onClick={() => {
            setOutcome(null);
            setOpen(true);
          }}
        >
          Change device password…
        </Button>
      )}
      <p role="status" className="text-sm">
        {outcome && CHANGED}
      </p>
      {outcome?.biometric_turned_off && <p className="text-sm">{BIOMETRIC_OFF}</p>}
    </div>
  );
}

function ChangePasswordForm({
  onCancel,
  onChanged,
}: {
  onCancel: () => void;
  onChanged: (change: PasswordChangeView) => void;
}) {
  const api = useApi();
  const [current, setCurrent] = useState("");
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const found = newPasswordProblem(password, confirmation);
    setProblem(found);
    if (found) {
      return;
    }
    setBusy(true);
    try {
      onChanged(await api.changePassword(current, password));
    } catch (error) {
      if (error instanceof IpcCallError && error.code === "wrong_password") {
        setCurrent("");
      }
      setProblem(describeError(error));
      setBusy(false);
    }
  }

  return (
    <form className="flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
      <p className="text-sm text-muted-foreground">
        A forgotten password cannot be reset. Keep the new one somewhere safe.
      </p>
      <CredentialName name={devicePasswordName()} />
      <PasswordField
        id="current-device-password"
        label="Current device password"
        name="device-password"
        autoComplete="current-password"
        value={current}
        onChange={setCurrent}
        disabled={busy}
      />
      <PasswordField
        id="replacement-password"
        label="New device password"
        name="new-device-password"
        autoComplete="new-password"
        value={password}
        onChange={setPassword}
        disabled={busy}
      />
      <PasswordStrengthMeter password={password} />
      <PasswordField
        id="repeat-replacement-password"
        label="Repeat new device password"
        name="repeat-device-password"
        autoComplete="new-password"
        value={confirmation}
        onChange={setConfirmation}
        disabled={busy}
      />
      {problem && (
        <p role="alert" className="text-sm text-destructive">
          {problem}
        </p>
      )}
      <div className="flex gap-2">
        <Button type="submit" disabled={busy || current === ""}>
          {busy ? "Changing… this takes a few seconds" : "Change password"}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

function PasswordField({
  label,
  onChange,
  ...props
}: {
  id: string;
  label: string;
  name: string;
  autoComplete: string;
  value: string;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <div className="flex flex-col gap-2">
      <Label htmlFor={props.id}>{label}</Label>
      <PasswordInput {...props} onChange={(event) => onChange(event.target.value)} />
    </div>
  );
}
