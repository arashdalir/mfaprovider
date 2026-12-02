# TASK-0037: Sync targets: each folder syncs to its own file

- Status: in-progress
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0034 (accepted), ADR-0018, ADR-0029, ADR-0030, ADR-0032

## Goal
A vault can have several sync targets, each with its own file (on any provider), keys and password. Each top-level folder, and everything in it, syncs to the target chosen for it; accounts outside folders use a default target. Existing vaults keep working as one target holding everything.

## Acceptance criteria
- [x] ADR-0034 accepted (2026-12-02, with the answers to its questions recorded in it).
- [x] Core: format v3 (targets list, placements) with a migration from v2 and a committed v2 sample kept as its fixture; spec `vault-format-v3.md`.
- [x] Core: a sync round for one target only reads and writes that target's records; records of other targets are never written to its file; moving a folder between targets (copy under new ids, tombstones in the old file).
- [x] Shell: sync commands take a target; per-target state and errors; `sync_now` isolates failures per target. (Automatic sync does not exist yet, TASK-0034: it will loop over the targets.)
- [x] UI: manage targets (turn on, join, rename, turn off with keep/remove), "Keep in" in the folder editor, default target, failed targets named. (The status icon naming the target that is behind belongs to TASK-0034.)
- [x] Docs: `docs/sync.md` explains targets, work/personal setup and the phone limit for work shares.
- [ ] Tried on real devices by the user.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user: sync work codes to a file hosted at work and private ones to OneDrive. Asked first for a per-code target; accepted per-folder targets provided each file can be on a different provider. Alternative kept in reserve: several separate vaults (ADR-0034, option 3).
- 2026-12-02: Rough size, honestly uncertain: more than the folders feature (new format version, multi-target sync service, a management screen). Phases: core model and migration, core per-target rounds, shell service and automatic sync, UI, docs.

- 2026-12-02: The user confirmed several folders may share one target and gave the example: private folders to OneDrive, Work to a file hosted by the employer, a Gov folder later to a third location. Written into ADR-0034; a fourth open question (settings per target) added.

## Progress log (append-only, dated)
- 2026-12-02: Task and ADR-0034 written. ADR accepted the same day on the user's go-ahead ("if we agree on this, you can start working on it"), with the answers to its four questions recorded in it.
- 2026-12-02: **Phase 1 done** (core 299 tests, shell 199, clippy and fmt clean in both). `VaultData.sync` is now `syncs: Vec<SyncState>` (each with a `name`), with `sync()`, `sync_mut()`, `set_sync()`, `clear_sync()` acting on the first (default) target, so the session and sync round are unchanged. Local payload v3 (`"syncs"` list), step `v2_to_v3` in `migrate.rs`, `vault-v2.bin` kept as its fixture and `vault-v3.bin` pins the current bytes, `docs/specs/vault-format-v3.md`. **Decision made on the way:** the sync file's payload stays at version 2 (`SHARED_PAYLOAD_VERSION = 2`), because shared data did not change, so a device on the v2 app (the phone) still reads what a v3 device writes; only the local vault file changes version, and a device keeps its own `vault.mfa.v2.bak` before the first save. Not done: the per-folder assignment, per-target rounds, anything in the shell or UI.

- 2026-12-02: **Phase 2 in progress.** Design as built (refines ADR-0034 without changing its decision): `VaultData.placements: Map<id, Placement>` (`Local` | `Target(sync_id)`), local-only, stored as an optional `"placements"` list in the v3 local payload (no new version; never in a sync file). A record resolves: own placement, else its folder's (top-level folder first), else the default target (first in `syncs`). Accounts outside folders can have an own placement too, so loose accounts that a non-default file brings in stay with that file instead of leaking to the default one. A sync round moves one target's records out into a view (`Partition::split_for`, no copies, no secret duplicated), merges with the file, and moves them back (`rejoin`); records of other targets are never touched by a file; records the file brings get an explicit placement if they would not resolve to it. Tombstones go to every file (an id reveals nothing). Unknown-type records travel with the default target only (limit: a non-default file's unknown-type records are not kept by this version). Core API now takes a target id; `Upload` carries its target; `PendingMove` and `PendingSyncSetup` too. **Phase 2 done** (core 322 tests, mfa-sync 114 and the rest green, clippy and fmt clean): model, payload, `targets.rs`, per-target `sync_ops`, `place_folder` (new ids, same creation dates, tombstones for the old ids; a folder that was in no file keeps its ids), `leave_target` (keep: placed Local; remove: deleted without markers), `set_default_sync` (nothing moves), `rename_sync`, `prepare_new_master_key` keeps a target's folders in it, tests for several targets in `session/sync_targets_tests.rs`. `mfa_sync::{sync_round, change_password_round, move_round}` take the target id. Not done: the shell still calls the old one-target shape (Phase 3).

- 2026-12-02: **Phase 3 done** (shell 209 tests, clippy, fmt clean). `sync_status` lists `targets` (id as hex, name, location, `isDefault`) and keeps `enabled`/`location` of the default; `sync_now` syncs every target in turn and names failures in `failed` (an error only when every target fails, so a one-target device behaves as before); `sync_reveal_secret`/`sync_turn_off(keepRecords)` take a target; new commands `sync_rename`, `sync_set_default`, `place_folder`; `FolderView.syncTarget`. The UI still calls the old shapes: that is Phase 4. Automatic sync (TASK-0034) is not built yet, so there is no loop to adapt; it will loop over `sync_status().targets`.

- 2026-12-02: **Phases 4 and 5 done.** UI: sync screen lists every target (`TargetCard`: rename, make default, show secret, turn off with keep/remove, per target), add another (turn on / join), report names failed targets; folder form has "Keep in"; folder cards say where a folder is kept once there are two or more targets; new targets get unique names (core). `docs/sync.md` and `vault-format-v3.md` updated. Green: core 323, mfa-sync 114 and the rest, shell 209, UI 369, clippy/fmt/typecheck/lint(0 errors)/build, cargo deny both. **Not verified on a real device or with real files**: placing and moving folders between two real providers, the v2 to v3 migration on a real vault, and the v3 build on the phone. A v3 APK was not built.

- 2026-12-02: After the user's request: joining moved into the turn-on flow ("Join an existing sync file…"), the phone's "choose a folder" option removed everywhere (enum, dialog, documents.rs, Android plugin, UI, tests, docs). New app icon from `app/src-tauri/icon-source/icon.svg` (timer ring and keyhole) via `pnpm tauri icon`; desktop and Android icons regenerated. Unsigned release exe rebuilt (v3 core), SHA-256 `40e68c00fc45c103ed5597273582e87edd8a04bc8bcf955e07536d93f50123e7`. Not launched. Android plugin change not compiled yet (no APK built).

## Phases (each leaves the tree green; behaviour for a one-target vault never changes)
1. **Core model and format v3:** `VaultData.sync_targets` (a list of `SyncState`, each with a name), `Folder.target`, `default_target`; v3 payload; v2 to v3 migration with the committed v2 sample as fixture. The sync round still works on the default target only.
2. **Core per-target rounds:** records of one target (folders with that target, their accounts and subfolders, and loose accounts if it is the default) go into its file; what a file brings is assigned to that target; join merges as today; moving a folder between targets (copy under new ids, same creation dates, tombstones in the old file); turning a target off (keep or remove).
3. **Shell:** commands take a target; the sync service and automatic sync loop over targets, errors isolated per target.
4. **UI:** manage targets, "Sync to" in the folder editor, default target setting, status icon naming the target that is behind.
5. **Docs and spec:** `vault-format-v3.md`, `docs/sync.md`.

## Next step
Waiting for the user to try it. Before any v3 APK or release exe: ask; build the PC dev app first (it migrates the dev vault to v3 and keeps `vault.mfa.v2.bak`). Open design questions seen while building: loose accounts cannot yet be placed individually in the UI (only via what a file brings in); unknown-type records of non-default files are not kept (documented limit); a never-synced folder that is placed Local still gets new ids and a deletion marker (harmless).
