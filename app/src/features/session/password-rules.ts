export const MIN_PASSWORD_LENGTH = 8;
/** The core's rule, said early (ADR-0018). */
export const MIN_SYNC_PASSWORD_LENGTH = 12;

/** The first problem with a new device password, or null if it is acceptable. */
export function newPasswordProblem(password: string, confirmation: string): string | null {
  return chosenPasswordProblem(password, confirmation, MIN_PASSWORD_LENGTH);
}

/** The first problem with a new sync password, or null if it is acceptable. */
export function newSyncPasswordProblem(password: string, confirmation: string): string | null {
  return chosenPasswordProblem(password, confirmation, MIN_SYNC_PASSWORD_LENGTH);
}

function chosenPasswordProblem(
  password: string,
  confirmation: string,
  minimum: number,
): string | null {
  if (password.length < minimum) {
    return `Use at least ${minimum} characters.`;
  }
  if (password !== confirmation) {
    return "The two passwords do not match.";
  }
  return null;
}
