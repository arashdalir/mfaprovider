# TASK-0030: Sync on the phone: choosing, reading and writing the sync file (TASK-0017 step 5)

- Status: in-progress
- Created: 2026-12-01
- Updated: 2026-12-01
- Related ADRs: ADR-0029 (accepted), ADR-0019, ADR-0026, ADR-0017, ADR-0028

## Goal
On Android the user can turn sync on, join, sync now, show the secret and turn sync off, with the sync file in a cloud app's folder, using the same screens as on a computer.

## Acceptance criteria
- [x] Shell: a sync file is a path (computer) or a document URI (phone), kept in the vault's provider setting; sync, turn on and join work with either (tests with a fake document store).
- [x] Kotlin plugin (written; built by the Android build, not yet tried on the phone): pick or create a document, keep the permission, read, write.
- [x] The Rust side calls the plugin; the page never supplies a URI.
- [x] Sync button and screens on the phone; the picker excuse is used when choosing.
- [ ] `docs/sync.md` says what is true; recorded results of a try on the user's phone (OneDrive, Google Drive).

## Decisions & notes (append-only, dated)
- 2026-12-01: ADR-0029 accepted by the user ("yes, accept ADR-0029 and build it").
- 2026-12-01: A document made by the system's "create" dialog already exists and is empty, so an empty document counts as "no file" for turn-on and join (`DocumentProvider`).

- 2026-12-01: The user could not see OneDrive in the picker when turning sync on. Cause (read from the phone with `content query`): OneDrive's root has flags 12 (search, recents) without `FLAG_SUPPORTS_CREATE` (1), which "create document" requires; Google Drive's flags (2097181) include it. OneDrive does appear for "open document". So the turn-on screen on a phone also offers "Use an empty file I made…" (open); an empty document counts as no file.
- 2026-12-01: At the user's request the turn-on screen on a phone also offers "Choose a folder for the file…": `ACTION_OPEN_DOCUMENT_TREE`, then the plugin finds or makes `mfa-provider.mfasync` in it (purpose `folder`). Not yet tried on the phone.
- 2026-12-02: The user's phone: OneDrive is not listed in the folder picker either, and a folder made there could not be picked (the root flags 12 lack `FLAG_SUPPORTS_CREATE` and, as far as I know, `FLAG_SUPPORTS_IS_CHILD`, which the tree picker needs; unconfirmed). Browsing OneDrive in the open-file picker works (its provider answers QueryFolder; the Files folder lists, e.g. the trial's `mfa-sync-trial.txt`). OneDrive therefore needs the empty file made by hand; the screen and docs say so. Not yet tried: that route with a real empty file; Google Drive with the folder button.
- 2026-12-02: The user's "empty" OneDrive file held one blank line (a carriage return and a newline, found with `content read`), so turn-on refused it. A document with only white space (and a byte order mark) now counts as empty.

## Progress log (append-only, dated)
- 2026-12-01: `ipc/sync_file.rs` (SyncFile, DocumentAccess, DocumentProvider with read-back), sync service uses it (shell tests 188, incl. two devices through a fake document store); `documents.rs` + `DocumentsPlugin.kt`; Sync button shown on phones, picker excuse used when choosing; UI tests 293. Android build started.

## Next step
Install the APK over USB; the user tries turn on / join / sync with OneDrive and Google Drive; record results here and in `docs/sync.md`.

- 2026-12-03 (user, on the phone, OneDrive): a file written by the app was not uploaded for about 38 minutes; **as soon as the user opened the OneDrive app on that folder, it uploaded** (PC copy changed 23:37:02). The write itself works. The app cannot see the upload, so a good round on the phone means "handed to OneDrive", not "in the cloud". Remedy to be decided: a spike on asking the provider to sync, honest wording with an "Open OneDrive" button, or a direct OneDrive provider (ADR-0035).

- 2026-12-03: After the user marked the sync file "available offline" (and set OneDrive's battery use to unrestricted), the phone reports "not a sync file, or damaged". The PC's copy is consistent (16553 bytes = 153 header + declared body). A public report (github.com/pekspro/CorruptFileDemo) says OneDrive's document provider can keep the old tail when a file is rewritten shorter; our reader rejects extra bytes. **Suspected, not confirmed** that this is what the phone reads. Proposed: truncate explicitly when writing, and read back after writing to compare.
