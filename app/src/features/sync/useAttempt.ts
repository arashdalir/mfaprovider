import { useState } from "react";

import { describeError } from "@/ipc/error-message";

/** One action at a time, remembering why the last one failed. */
export function useAttempt() {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  async function attempt(action: () => Promise<void>) {
    setBusy(true);
    setProblem(null);
    try {
      await action();
    } catch (error) {
      setProblem(describeError(error));
    } finally {
      setBusy(false);
    }
  }

  return { busy, problem, setProblem, attempt };
}
