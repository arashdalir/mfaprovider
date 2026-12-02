import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { devicePasswordName } from "@/features/credentials/credential-names";
import { useApi } from "@/ipc/api-context";
import { IpcCallError, type BiometricStatus } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";

export function UnlockScreen({ onUnlocked }: { onUnlocked: () => void }) {
  const api = useApi();
  const [password, setPassword] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const [biometrics, setBiometrics] = useState<BiometricStatus | null>(null);

  useEffect(() => {
    api.biometricStatus().then(setBiometrics, () => setBiometrics(null));
  }, [api]);

  const unlockWithBiometrics = useCallback(
    async (offered: boolean) => {
      setBusy(true);
      setProblem(null);
      try {
        await api.unlockWithBiometric();
        onUnlocked();
      } catch (error) {
        // Turning down a prompt the app opened by itself is an answer, not a problem.
        if (!(offered && error instanceof IpcCallError && error.code === "biometric_cancelled")) {
          setProblem(describeError(error));
        }
        api.biometricStatus().then(setBiometrics, () => setBiometrics(null));
      } finally {
        setBusy(false);
      }
    },
    [api, onUnlocked],
  );

  const mayUseBiometrics = biometrics?.enabled === true && !biometrics.password_due;
  useOfferFingerprint(mayUseBiometrics, () => void unlockWithBiometrics(true));

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setProblem(null);
    try {
      await api.unlock(password);
      setPassword("");
      onUnlocked();
    } catch (error) {
      setPassword("");
      setProblem(describeError(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Card className="mx-auto mt-12 w-full max-w-sm">
      <CardHeader>
        <CardTitle>
          <h2>Unlock</h2>
        </CardTitle>
      </CardHeader>
      <CardContent>
        {mayUseBiometrics && (
          <Button
            type="button"
            variant="secondary"
            className="mb-4 w-full"
            disabled={busy}
            onClick={() => void unlockWithBiometrics(false)}
          >
            Unlock with fingerprint or face
          </Button>
        )}
        {biometrics?.enabled && biometrics.password_due && (
          <p className="mb-4 text-sm text-muted-foreground">
            It has been a while: please type your password once.
          </p>
        )}
        <form className="flex flex-col gap-4" onSubmit={(event) => void submit(event)}>
          <CredentialName name={devicePasswordName()} />
          <div className="flex flex-col gap-2">
            <Label htmlFor="password">Device password</Label>
            <PasswordInput
              id="password"
              name="device-password"
              autoComplete="current-password"
              autoFocus
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              disabled={busy}
            />
          </div>
          {problem && (
            <p role="alert" className="text-sm text-destructive">
              {problem}
            </p>
          )}
          <Button type="submit" disabled={busy || password === ""}>
            {busy ? "Unlocking…" : "Unlock"}
          </Button>
        </form>
      </CardContent>
    </Card>
  );
}

/**
 * Asks for the fingerprint by itself whenever the unlock screen is on the screen, once for
 * each time the app comes back. Cancelling leaves the password box, which is always there.
 */
function useOfferFingerprint(allowed: boolean, offer: () => void) {
  const offered = useRef(false);
  const latestOffer = useRef(offer);
  useEffect(() => {
    latestOffer.current = offer;
  });
  useEffect(() => {
    if (!allowed) {
      return;
    }
    const offerIfShown = () => {
      if (document.visibilityState === "hidden") {
        offered.current = false;
      } else if (!offered.current) {
        offered.current = true;
        latestOffer.current();
      }
    };
    offerIfShown();
    document.addEventListener("visibilitychange", offerIfShown);
    return () => document.removeEventListener("visibilitychange", offerIfShown);
  }, [allowed]);
}
