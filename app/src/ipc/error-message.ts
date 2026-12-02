import { IpcCallError, type IpcErrorCode } from "./client";

const MESSAGES: Record<IpcErrorCode, string> = {
  locked: "The vault is locked.",
  no_vault: "There is no vault yet.",
  already_exists: "A vault already exists.",
  wrong_password: "Wrong password.",
  weak_password: "This password is too easy to guess. It must be rated at least Fair.",
  password_required: "This file needs a password.",
  password_due: "Please type your password this time.",
  biometric_unavailable: "Fingerprint or face unlock is not available on this device.",
  biometric_not_enabled: "Fingerprint or face unlock is not turned on.",
  biometric_cancelled: "Cancelled.",
  biometric_failed: "Fingerprint or face was not recognised.",
  biometric_invalidated:
    "The device's fingerprints or face changed, so this unlock was switched off. Use your password.",
  not_found: "That account no longer exists.",
  sync_not_set_up: "Sync is not turned on.",
  sync_file_exists: "There is already a file there. Choose another name, or join it instead.",
  sync_file_missing: "The sync file is not where it was expected.",
  sync_file_damaged: "That is not a sync file, or it is damaged.",
  sync_file_newer: "This sync file needs a newer version of the app.",
  sync_other_key: "The sync file has new keys. This device has to join it again.",
  sync_cannot_open:
    "The sync password or sync secret is wrong, or the file is damaged.",
  sync_busy: "The sync file kept changing. Try again in a moment.",
  sync_unavailable: "The sync file could not be read or written.",
  invalid_input: "Some of the input is not valid.",
  unsupported: "This account type is not supported by this version.",
  storage_failed: "The vault file could not be read or written.",
  corrupt_vault: "The vault file is damaged or from a newer version.",
};

/** User-facing text for a failure code the core reported. */
export function describeCode(code: IpcErrorCode): string {
  return MESSAGES[code];
}

/** User-facing text for any failure from the core; never includes secrets. */
export function describeError(error: unknown): string {
  if (error instanceof IpcCallError) {
    return error.code === "invalid_input" && error.message !== error.code
      ? error.message
      : MESSAGES[error.code];
  }
  return "Something went wrong.";
}

export function isLockedError(error: unknown): boolean {
  return error instanceof IpcCallError && error.code === "locked";
}

export function isPasswordRequired(error: unknown): boolean {
  return error instanceof IpcCallError && error.code === "password_required";
}
