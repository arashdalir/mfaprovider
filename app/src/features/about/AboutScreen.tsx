import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";

/** What the app is, which version it is, and where its source lives. */
export function AboutScreen() {
  const api = useApi();
  const [version, setVersion] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .appVersion()
      .then((found) => !cancelled && setVersion(found))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [api]);

  async function openProjectPage() {
    setProblem(null);
    try {
      // The browser covers the app for a moment; that must not lock it (ADR-0028, ADR-0033).
      await api.expectSystemScreen();
      await api.openProjectPage();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  return (
    <section aria-label="About" className="flex flex-col gap-3">
      <h2 className="text-lg font-semibold">About mfa-provider</h2>
      <p className="text-sm">
        An authenticator for time-based and counter-based codes. Your accounts stay in an encrypted
        vault on your devices, and there is no server of ours.
      </p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        <dt className="text-muted-foreground">Version</dt>
        <dd>{version ?? "…"}</dd>
        <dt className="text-muted-foreground">Licence</dt>
        <dd>AGPL-3.0-or-later</dd>
      </dl>
      <Button variant="outline" className="self-start" onClick={() => void openProjectPage()}>
        Project on GitHub
      </Button>
      {problem && (
        <p role="alert" className="text-sm text-destructive">
          {problem}
        </p>
      )}
    </section>
  );
}
