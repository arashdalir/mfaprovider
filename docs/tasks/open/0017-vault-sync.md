# TASK-0017: Synchronise the vault between devices

- Status: in-progress (phase 1)
- Created: 2026-11-26
- Updated: 2026-11-30
- Related ADRs: ADR-0008 (accepted: sync via a user-selected cloud file, phased), ADR-0018 (accepted: master key, sync secret, merge rules); spec `docs/specs/sync-format-v1.md` (accepted); guide `docs/sync.md`, ADR-0011 (vault file format), ADR-0003, ADR-0010 (proposed)

## Goal
(User request, 2026-11-26.) An account added on one device shows up on the others. The user also asked for a link-based setup (Google Drive or OneDrive link to a password-protected folder) where the link and password can be changed later.

## What ADR-0008 already decides
- Sync unit: the encrypted vault file; same master password on every device; biometric wraps stay device-local.
- Merge per entry by `id`, last-writer-wins on `updated_at`, tombstones for deletes; merge on decrypted data inside the core, then re-encrypt.
- Phases behind a `StorageProvider` trait in `mfa-sync`: (1) a file or folder the user picks (Google Drive/OneDrive/Syncthing clients do the transport; on Android the Storage Access Framework exposes cloud providers), (2) WebDAV, (3) direct Google Drive/OneDrive APIs (OAuth).
- Conflicted copies made by cloud clients are detected and merged; atomic writes with a header version/etag; opt-in.

## Where the user's idea does not fit as worded
A share *link* to a password-protected folder is a web page, not something an app can read or write: Google Drive has no password-protected links, and OneDrive's are checked by the web page, not an API. The password-protected-folder idea maps to phase 2 (WebDAV: URL + user + password, changeable in settings) or phase 3 (OAuth sign-in per provider). Phase 1 (pick a synced folder) needs neither.

## Open questions for the user
1. Start with phase 1 (pick a folder kept in sync by the Drive/OneDrive app; works on desktop and, through Android's file picker, on the phone)? It is the smallest way to get "add on one device, see it on the others".
2. Are WebDAV (phase 2) and direct provider APIs (phase 3) wanted later, and in which order?

## Acceptance criteria
- [x] Decision on the phase to build first (user: phase 1, a synced file)
- [ ] Task broken down for that phase (merge in core with tombstones first; the vault model already has tombstones, see TASK-0007/ADR-0004)
- [ ] Implementation with tests using a fake provider; no secrets in logs

## Decisions & notes (append-only, dated)
- 2026-11-26: Task created from the user's idea. First version of this file wrongly treated the design as open and promised a new ADR; ADR-0008 (accepted 2026-11-12) already covers it, so this file now points there. No new ADR needed unless the user wants to change ADR-0008.
- 2026-11-26: **Purpose stated by the user:** an account added on one device must show up on the others.

## Progress log (append-only, dated)
- 2026-11-26: Task created and corrected.

- 2026-11-27: The user said to start phase 1 once CI was green (it was, on 9ad9c48). ADR-0018 written (proposed).

## Breakdown of phase 1
1. [x] Core: pure merge of two `VaultData` with tests (ADR-0018 rules). Does not depend on the key decision.
2. [x] Core: sync file container (spec, with golden vector), sync secret text form, typed `sync` field in the local vault (never copied into the sync file or an export, with tests), turn on / join / sync cycle / change sync password / new master key. (ADR-0018 and the spec accepted 2026-11-27.)
3. [x] `mfa-sync`: `StorageProvider` trait (read with version, write only over that version), file implementation, fake for tests.
4. [ ] Shell and UI: turn on / join (scan or type the secret) / turn off, recovery sheet, choose the file, status and warnings, change sync password, new master key, replace a damaged file, conflicted copies. Device password before changes, sync password twice for a repair (ADR-0020); names and one secret per form (ADR-0021). Keep `docs/sync.md` true to what is built.
5. [~] (TASK-0030, in progress) Android: Storage Access Framework plugin (pick or create a document, keep the permission); the picker excuse of ADR-0017 applies. **Biggest unknown:** whether the Drive and OneDrive apps give a lasting, writable document, and their writes are not atomic. Try this on the user's phone early.
6. [ ] Tried across the PC and the phone; results recorded here.

- 2026-11-27: Step 1 done: `mfa_core::vault::merge` (`merge(local, remote) -> Merged {data, local_changed, remote_changed}`), changes detected by a SHA-256 digest of each entry (also the tie-break), 13 tests (mfa-core 181), clippy clean. Nothing calls it yet.
- 2026-11-27: TASK-0012's Android CI job passed on its first run (9ad9c48).

- 2026-11-27: Review discussion. The user chose: two passwords (device and sync), a separate master key instead of one shared vault key, and a second secret; asked for thorough GitHub documentation. ADR-0018 rewritten (still proposed), format spec drafted, guide `docs/sync.md` written. The merge code is unaffected.

- 2026-11-27: The user accepted ADR-0018 and the format spec, and would prefer OneDrive.

- 2026-11-27: Checked over adb on the Pixel: OneDrive 7.64.2 (`com.microsoft.skydrive`) is installed and registers a documents provider (`content.StorageAccessProvider`). This says nothing yet about whether a picked file stays writable.

- 2026-11-27: OneDrive trial built at the user's request: a temporary debug-only activity "Sync trial" in `app/src-tauri/gen/android/app/src/debug/` (**deliberately uncommitted; delete the folder afterwards**), writing only to files whose name contains `sync-trial`. Dummy file `mfa-sync-trial.txt` created in the PC's OneDrive folder. Four questions: pick the file; keep access after a restart; write and have it upload; see a change made on the PC.

- 2026-11-27: **OneDrive trial results** (Pixel 10a, OneDrive 7.64.2; one run):
  1. Picking `mfa-sync-trial.txt` in OneDrive: works (user).
  2. Access after a phone restart: works; the screen showed `kept permission: read=true write=true` (user).
  3. Writing with mode `wt`: `read-back MATCHES`; the line reached the PC, before and after the restart (checked on the PC; first one about 1 s after the phone's timestamp, by the file's modification time; second 2 s). No conflict copy seen.
  4. Seeing a PC change: **the first read after the restart returned the old content**, the second the new (user). Probably a cached copy refreshed in the background; not proven. The phone's next write kept the PC's line.
  Not tried: creating a new document from the app, `ContentResolver.refresh`, offline behaviour, writing while stale, interrupted writes, large delays. The phone log was lost in the restart.
  **For the design:** one read must not be taken as current. A stale read is harmless to merge, but a write after it can replace a newer cloud version, and a content-hash version check would not notice; devices re-merge their own changes later (a password-slot change is the exception).

- 2026-11-27: Create trial: the user created `mfa-sync-trial-created.txt` from the phone. **Unconfirmed:** the file was not found anywhere in the PC's OneDrive folder; where it was saved is not known (phone log lost, adb unreachable). Test code (`src/debug`) deleted; the installed app on the phone still has the trial screen until the next install.
- 2026-11-27: The user went to sleep and asked for the next steps to be planned and carried out, to be checked tomorrow. Plan, in order:
  1. Write ADR-0019 (storage providers, location settings, stale reads), **proposed only**; no accepted document is changed.
  2. Step 2 in `mfa-core`, test first, each part committed on its own: (a) sync secret and its text/QR form; (b) sync file container per the accepted spec, with golden vector; (c) typed `sync` field in the local vault, never copied by a merge or into a sync file; (d) session operations: turn on, join, sync cycle, change sync password, new master key, repair. The location stays the accepted spec's `location: text` until ADR-0019 is accepted.
  3. Update `docs/sync.md` and this file, push, check CI.
  Not planned for tonight: shell, UI, Android file access, anything on the phone.

- 2026-11-27: **Step 2 done** (core only, nothing in the app calls it). `vault/sync_secret.rs`, `vault/sync_file.rs`, `vault/sync_state.rs`, `vault/session/sync_ops.rs`. Operations: `prepare_new_sync`/`commit_new_sync` (turn on, new master key), `prepare_join`/`preview_join`/`commit_join`, `sync`, `change_sync_password`, `replacement_sync_file`, `record_upload`, `disable_sync`, `reveal_sync_secret`, `sync_status`. They take and return bytes; file access is step 3. Checked locally: core 225 + 114 + 8 + 4 tests, shell 147, UI 191, fmt, clippy, typecheck. **CI not run (not pushed).**
  Points the user should know:
  - The golden vector was produced by this code: it pins the format and does not prove the cryptography; of it only HKDF is checked against an independent vector (RFC 5869). To be covered by the security review (TASK-0013).
  - Only showing the sync secret asks for the device password in the core (as ADR-0018 says). Whether a password change, new master key, repair or turning sync off should ask too is for the shell step.
  - A replacement file cannot verify the typed password, so the UI must ask for it twice. It must be offered only for a damaged or missing file.
  - An unknown field beside `revision` and `vault` in a sync payload is refused (it could not be written back).
  - Duplicates dropped on joining leave no deletion marker. If such an id had been shared through an earlier sync group and another device brings it back, the account would appear twice.
  - ADR-0018's "no export holds the sync settings" has no test yet because no export exists (TASK-0011 must add it). The sync payload is tested.
  - The warning for a returning old password lock belongs to ADR-0019 and is not built. The location is the accepted spec's single text.

- 2026-11-27: The user **accepted ADR-0019** and agreed with the morning report’s suggestions: the app asks for the device password before changing the sync password, making a new master key, repairing the file or turning sync off; repair asks for the sync password twice and is offered only for a damaged or missing file. New request: password fields must be defined so password managers offer to save them, with the sync secret and the two passwords named apart so they never overwrite each other.
  Plan: (1) record this as ADRs; (2) core: require the device password for those operations, test first; (3) UI: name the existing password fields for password managers, keep other secret fields out of them; (4) docs. The sync screens do not exist yet; they get the same rules in step 4.

- 2026-11-27: Done, checked locally. Core (ADR-0020): the device password is required for the sync password change, new master key (now `prepare_new_master_key`; `prepare_new_sync` refuses while sync is on), repair and turning off; `replacement_sync_file` takes what is there now and refuses a file that opens, has another master key or is from a newer version. UI (ADR-0021, proposed): "Master password" is now "Device password"; every password form has its own user name; the reveal-key password moved out of the account form into its own form (the button is now below Save); account fields have autocomplete off. Not seen in the running app, and **no password manager has been tried**.

- 2026-11-27: Pushed after the user’s GitHub sign-in; CI passed on 35603a8.
- 2026-11-30: Phone (user): an entry for the app can be added by hand in Google Password Manager, but the password field does not suggest it. Opening the password manager did not lock the app. Whether it offers to save was not reported. The user parked the password manager topic for now, as no solution is known; ADR-0021 stays proposed.
- 2026-11-30: User: sync is a good next task.
- 2026-11-30: User: "start sync. importers can wait until after it." Step 3 started. Plan, test first, each part committed on its own:
  (a) core + spec: `sync.location` becomes `sync.provider {kind, settings}` (settings wiped from memory when dropped, never in debug output or the status);
  (b) core + spec: after a password change is uploaded, remember the new password lock and the ones it replaced, and report when a replaced one is seen again until the new one has been seen (ADR-0019);
  (c) new crate `mfa-sync`: provider interface with guarantees, local file provider, a fake that can misbehave, a shared conformance suite, and one sync round (read, merge, write over that version, retry on conflict) tested with two devices.
  Not in this step: screens, shell commands, Android.
- 2026-11-30: **Step 3 done** (nothing in the app calls it yet). (a) and (b) are in core and the format spec. (c) crate `mfa-sync`: `StorageProvider`, `FileProvider`, `MemoryProvider` (fake), `conformance::check` (run on both), `sync_round` and `change_password_round` (3 attempts on conflict; a missing file is reported, never created). Checked locally: core 242 + 114 + 8 + 4 and mfa-sync 8 + 9 tests, shell 150, fmt, clippy, core `cargo deny`. The tests for (a) and (b) were seen failing first; those of (c) were written first but only run once the code existed.
  Points for later:
  - "A new master key needs a new place" compares the whole provider settings. That is right for a path or document address; for WebDAV (phase 2) a changed sign-in alone must not count as a new place.
  - ADR-0019's "reads again before writing where the provider can refresh": there is no refresh in the interface; a file has nothing to refresh. Decide for Android (step 5).
  - ADR-0019's "checks again at the next opportunity after writing" is scheduling, for step 4.
  - Moving the sync file to another provider (ADR-0019) has no operation yet. Whether it asks for the device password is open (ADR-0020 does not list it).
  - A repair has no round in `mfa-sync` yet; step 4 writes `replacement_sync_file` over the version it showed the user.
- 2026-11-30: Pushed; CI passed on 6670cb5.
- 2026-11-30: step 4 screens that set a sync password use `PasswordStrengthMeter` (ADR-0024,
  TASK-0026).
- 2026-11-30: User: require the device password for moving the sync file (ADR-0025); start step 4.
  Step 4 in parts, each test first and committed on its own:
  - 4a core and `mfa-sync`: move the sync file (device password first; the device points to the
    new place only once the file there opens with its keys, which also covers a second device
    following a move).
  - 4b choosing the file on desktop. Needs a decision (ADR): the app has no file dialog yet.
    The path should be chosen and kept on the Rust side, never supplied by the page.
  - 4c shell: sync commands over `mfa-sync` (status, turn on, join, sync now, turn off).
  - 4d UI for those, with the recovery sheet and warnings.
  - 4e change sync password, new master key, repair, move; conflicted copies; automatic rounds.
- 2026-11-30: **4a done**, tests first: core `prepare_move`/`commit_move`, `mfa_sync::move_round`.
  Core 256 + 114 + 8 + 4, mfa-sync 8 + 14, shell 151, clippy, fmt, core `cargo deny`.
  For 4e: the old file stays, and a device that has not moved keeps syncing to it unnoticed, so
  the UI must say what to do with it (ADR-0019: remove it once; a device then reports it
  missing and must not be offered a repair there without that explanation). An interrupted copy
  can leave a half-written file at the new place, which a retry refuses: the user has to remove
  it.
- 2026-11-30: ADR-0026 proposed (the file dialog, for 4b).
- 2026-11-30: 4b and 4c started. Commands: status, choose the file, turn on (begin: show the
  secret; finish: create the file, then commit), join (preview, finish), sync now, show the
  secret, turn off. Anything pending is dropped when the vault locks.
- 2026-11-30: **4b and 4c done**: `sync_dialog.rs` (library: `rfd` 0.18, MIT, called from Rust,
  so no plugin and no screen permission; it needs Rust 1.92, the app's minimum was raised),
  `ipc/sync_service.rs`, ten commands, client and error messages. A second designated
  secret crossing was added to the `no_secrets` test: `RevealedSyncSecret.sync_secret_text`.
  Checked locally: shell 169, UI 261, typecheck, clippy, fmt, `cargo deny` (core and app). The
  sync tests were written first but first ran once the code existed. **No dialog or sync command
  has been run in the real app.** No screens yet. Not built for Android (the dialog returns
  nothing there).
  Open: the service stays held while the sync file is read and written; a cloud folder that has
  to download the file first would stall locking and codes. Look at this with the automatic
  rounds (4e).
- 2026-11-30: CI passed on 3607064 (4b, 4c).
- 2026-11-30: 4d started, tests first. A "Sync" screen of its own, offered on desktop only
  (the file dialog returns nothing on a phone). Turn on: choose the file, sync password twice
  with the meter, recovery sheet, confirm. Join: choose the file, sync secret (typed), sync
  password (two forms, ADR-0021), preview, confirm, then one round. On: where the file is,
  sync now, show the secret, turn off. Leaving a flow cancels what is pending.
  Not in 4d: scanning the secret with the camera; printing or saving the recovery sheet.

- 2026-11-30: **4d done**, tests first: `app/src/features/sync/`, a "Sync" button on desktop,
  `docs/sync.md` brought up to date. UI 293, typecheck, lint, build. **Not yet tried in the
  real app**: neither the file dialog nor any sync command has run there.
  For 4e or later: the app cannot print or save the recovery sheet (saving it would be a
  plaintext export, which needs its own confirmation); no scanning of the secret; minimising
  during turn-on locks the app and a new secret is made on the next try (the screen says so).
- 2026-11-30: CI passed on dfa430b (TASK-0028) and 6d4b041 (4d).
- 2026-12-01: installed the 6d4b041 debug APK on the user's phone over USB, over the existing app (data kept). Wi-Fi was too slow to copy it. Phones have no sync screens yet (step 5).

## Next step
1. The user tries sync in the real app (turn on, sync now, show secret, turn off); fix what
   that finds. Then 4e.
2. Parked: password managers (the review of ADR-0021 is still open).

- 2026-12-03: At the user's confirmation, the phone app was uninstalled from the main profile and the Private space (both vaults deleted) and installed fresh in the main profile only (always `adb install --user 0`; never in Private space or the work profile). Next: join the sync file from scratch.

- 2026-12-03: The password-manager entry name carries a random per-installation code (`android-xxxx`), kept in the page's storage, so a reinstall changes it and the old entry is not overwritten. Reported by the user; a stable name is to be decided (ADR-0021 is still proposed).
