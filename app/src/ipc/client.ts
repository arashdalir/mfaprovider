// The only module that talks to the Rust core (ADR-0012). Everything the UI may ask for is a
// typed function here; `no-restricted-imports` stops other files importing Tauri's `invoke`.
import { invoke } from "@tauri-apps/api/core";

import type { BiometricStatus } from "./generated/BiometricStatus";
import type { DraftEditsRequest } from "./generated/DraftEditsRequest";
import type { DraftView } from "./generated/DraftView";
import type { DuplicateView } from "./generated/DuplicateView";
import type { EntryChangesRequest } from "./generated/EntryChangesRequest";
import type { EntryView } from "./generated/EntryView";
import type { FolderChangesRequest } from "./generated/FolderChangesRequest";
import type { FolderMergeView } from "./generated/FolderMergeView";
import type { FolderView } from "./generated/FolderView";
import type { ImportChoice } from "./generated/ImportChoice";
import type { NewFolderRequest } from "./generated/NewFolderRequest";
import type { ImportDecision } from "./generated/ImportDecision";
import type { ImportFormatView } from "./generated/ImportFormatView";
import type { ImportItemView } from "./generated/ImportItemView";
import type { ImportPreview } from "./generated/ImportPreview";
import type { ImportResult } from "./generated/ImportResult";
import type { ImportStatus } from "./generated/ImportStatus";
import type { IpcError } from "./generated/IpcError";
import type { IpcErrorCode } from "./generated/IpcErrorCode";
import type { NewEntryRequest } from "./generated/NewEntryRequest";
import type { OtpTypeView } from "./generated/OtpTypeView";
import type { PasswordStrengthView } from "./generated/PasswordStrengthView";
import type { RevealedSecret } from "./generated/RevealedSecret";
import type { RevealedSyncSecret } from "./generated/RevealedSyncSecret";
import type { SyncFilePurpose } from "./generated/SyncFilePurpose";
import type { SyncJoinPreview } from "./generated/SyncJoinPreview";
import type { PasswordChangeView } from "./generated/PasswordChangeView";
import type { SyncRoundView } from "./generated/SyncRoundView";
import type { SyncStatusView } from "./generated/SyncStatusView";
import type { VaultStatus } from "./generated/VaultStatus";

export type {
  CodeState,
} from "./generated/CodeState";
export type { BiometricStatus, DraftEditsRequest, DraftView };
export type {
  ImportChoice,
  ImportDecision,
  ImportFormatView,
  ImportItemView,
  ImportPreview,
  ImportResult,
  ImportStatus,
};
export type { EntryChangesRequest, EntryView, IpcError, IpcErrorCode, NewEntryRequest };
export type { DuplicateView, RevealedSecret, VaultStatus };
export type { OtpTypeView };
export type { ParamKindView } from "./generated/ParamKindView";
export type { ParamSpecView } from "./generated/ParamSpecView";

/** What a rejected command call becomes; `code` is the stable, switchable part. */
export class IpcCallError extends Error {
  readonly code: IpcErrorCode;

  constructor(error: IpcError) {
    super(error.message ?? error.code);
    this.name = "IpcCallError";
    this.code = error.code;
  }
}

function isIpcError(value: unknown): value is IpcError {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { code?: unknown }).code === "string"
  );
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (isIpcError(error)) {
      throw new IpcCallError(error);
    }
    throw error;
  }
}

export const ipc = {
  vaultStatus: () => call<VaultStatus>("vault_status"),
  listOtpTypes: () => call<OtpTypeView[]>("list_otp_types"),
  createVault: (password: string) => call<void>("create_vault", { password }),
  unlock: (password: string) => call<void>("unlock", { password }),
  ratePassword: (password: string) => call<PasswordStrengthView>("rate_password", { password }),
  lock: () => call<void>("lock"),
  /** The app left the screen; the core locks the vault if its policy says so. */
  reportBackgrounded: () => call<void>("report_backgrounded"),
  reportForegrounded: () => call<void>("report_foregrounded"),
  /** Call as the user opens a file picker, so that on a phone the trip does not lock. */
  expectSystemScreen: () => call<void>("expect_system_screen"),
  syncStatus: () => call<SyncStatusView>("sync_status"),
  /** Opens the app's own file dialog; resolves to the picked path for display, or null. */
  chooseSyncFile: (purpose: SyncFilePurpose) =>
    call<string | null>("choose_sync_file", { purpose }),
  syncBeginTurnOn: (syncPassword: string) =>
    call<RevealedSyncSecret>("sync_begin_turn_on", { syncPassword }),
  syncFinishTurnOn: () => call<void>("sync_finish_turn_on"),
  syncPreviewJoin: (secret: string, syncPassword: string) =>
    call<SyncJoinPreview>("sync_preview_join", { secret, syncPassword }),
  syncFinishJoin: () => call<void>("sync_finish_join"),
  syncCancel: () => call<void>("sync_cancel"),
  syncNow: () => call<SyncRoundView>("sync_now"),
  /** Whether the target's file holds changes not merged here yet; merges nothing. */
  /** The code in the device password's name; `null` where the system has no id for it. */
  deviceCode: () => call<string | null>("device_code"),
  syncLook: (target: string) => call<boolean>("sync_look", { target }),
  syncRevealSecret: (target: string, devicePassword: string) =>
    call<RevealedSyncSecret>("sync_reveal_secret", { target, devicePassword }),
  /** Forgets one sync target; its accounts stay on this device, or go with `keepRecords` false. */
  syncTurnOff: (target: string, devicePassword: string, keepRecords: boolean) =>
    call<void>("sync_turn_off", { target, devicePassword, keepRecords }),
  syncRename: (target: string, name: string) => call<void>("sync_rename", { target, name }),
  syncSetDefault: (target: string) => call<void>("sync_set_default", { target }),
  setAutoSync: (enabled: boolean, intervalMinutes: number) =>
    call<void>("set_auto_sync", { enabled, intervalMinutes }),
  syncWarningsSeen: () => call<void>("sync_warnings_seen"),
  recordActivity: () => call<void>("record_activity"),
  setIdleLock: (seconds: number | null) => call<void>("set_idle_lock", { seconds }),
  listEntries: () => call<EntryView[]>("list_entries"),
  addEntry: (request: NewEntryRequest) => call<string>("add_entry", { request }),
  editEntry: (id: string, request: EntryChangesRequest) =>
    call<void>("edit_entry", { id, request }),
  deleteEntry: (id: string) => call<void>("delete_entry", { id }),
  appVersion: () => call<string>("app_version"),
  openProjectPage: () => call<void>("open_project_page"),
  listFolders: () => call<FolderView[]>("list_folders"),
  addFolder: (request: NewFolderRequest) => call<string>("add_folder", { request }),
  editFolder: (id: string, request: FolderChangesRequest) =>
    call<void>("edit_folder", { id, request }),
  previewFolderMerge: (source: string, into: string) =>
    call<FolderMergeView>("preview_folder_merge", { source, into }),
  mergeFolders: (source: string, into: string, drop: string[]) =>
    call<void>("merge_folders", { source, into, drop }),
  deleteFolder: (id: string) => call<void>("delete_folder", { id }),
  /** Keeps a folder in a sync target's file, or on this device only with null. */
  placeFolder: (id: string, target: string | null) => call<void>("place_folder", { id, target }),
  putEntryInFolder: (entryId: string, folderId: string | null) =>
    call<void>("put_entry_in_folder", { entryId, folderId }),
  moveFolder: (id: string, position: number) => call<void>("move_folder", { id, position }),
  moveEntry: (id: string, position: number) => call<void>("move_entry", { id, position }),
  advanceCounter: (id: string) => call<void>("advance_counter", { id }),
  revealSecret: (id: string, password: string) =>
    call<RevealedSecret>("reveal_secret", { id, password }),
  changePassword: (current: string, replacement: string) =>
    call<PasswordChangeView>("change_password", { current, replacement }),
  draftFromLink: (text: string) => call<DraftView[]>("draft_from_link", { text }),
  /** `image` is the file's bytes as base64. */
  draftFromImage: (image: string) => call<DraftView[]>("draft_from_image", { image }),
  addDraft: (id: number, edits: DraftEditsRequest) => call<string>("add_draft", { id, edits }),
  /** Whether the account about to be added is already in the vault (null = no). */
  checkDuplicate: (request: NewEntryRequest) =>
    call<DuplicateView | null>("check_duplicate", { request }),
  checkDraftDuplicate: (id: number, edits: DraftEditsRequest) =>
    call<DuplicateView | null>("check_draft_duplicate", { id, edits }),
  biometricStatus: () => call<BiometricStatus>("biometric_status"),
  /** Asks for the device password again before the device keeps a copy of the vault key. */
  biometricEnable: (password: string) => call<void>("biometric_enable", { password }),
  biometricDisable: () => call<void>("biometric_disable"),
  unlockWithBiometric: () => call<void>("unlock_with_biometric"),
  setBiometricRepromptDays: (days: number) =>
    call<void>("set_biometric_reprompt_days", { days }),
  discardDrafts: () => call<void>("discard_drafts"),
  listImportFormats: () => call<ImportFormatView[]>("list_import_formats"),
  /**
   * `file` is a text export or a ZIP archive as base64; an archive needs its `password`.
   * Nothing in the vault changes until `importApply`.
   */
  importPreview: (format: string, file: string, password: string | null = null) =>
    call<ImportPreview>("import_preview", { format, file, password }),
  importApply: (choices: ImportChoice[]) => call<ImportResult>("import_apply", { choices }),
  importDiscard: () => call<void>("import_discard"),
};
