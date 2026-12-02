# ADR-0029: How the phone reads and writes the sync file

- Status: accepted
- Date: 2026-12-01 (accepted the same day; user: "yes, accept ADR-0029 and build it")
- Related tasks: TASK-0017 (step 5)
- Refines: ADR-0019 (storage provider), ADR-0026 (the shell owns the file dialog), ADR-0017 (picker excuse)

## Context
On a computer the sync file is a path, picked in a dialog the Rust side opens (ADR-0026). On Android an app cannot use paths in a cloud folder. It gets a **document URI** from the system's Storage Access Framework (SAF), and Google Drive, OneDrive and similar apps answer SAF requests themselves. Three things are not known yet and decide the design:
- whether the URI keeps working after the app restarts (an earlier one-phone trial with OneDrive: yes, after `takePersistableUriPermission`);
- whether a write reaches the cloud and other devices (same trial: yes);
- whether a read after a restart is current (same trial: **the first read returned an old copy**, the next was current).

## Options considered
1. **A Kotlin plugin, like the existing keystore plugin, that opens the picker and reads and writes through `ContentResolver`; Rust implements `StorageProvider` on top of it.** Matches the existing structure and ADR-0026: the page never supplies a URI.
2. **Let the page call a community SAF plugin.** Less code, but the page could then choose what the app writes to, against ADR-0026, and the dependency adds supply-chain surface.
3. **Copy the file into the app's own folder and let the user sync that folder with another app.** Avoids SAF, but no phone sync app offers a folder in the app's private storage, so it does not work.

## Decision
Option 1.
- **Picking:** the plugin starts `ACTION_OPEN_DOCUMENT` (join) or `ACTION_CREATE_DOCUMENT` (turn on, name `mfa-provider.mfasync`), takes the persistable read and write permission, and hands the URI to Rust only. The picker excuse of ADR-0017 covers the trip.
- **Folder instead of file (added 2026-12-01, at the user's request):** some cloud apps cannot create a file from the "save" picker (OneDrive's top-level entry lacks the create flag, so the picker hides it), though their folders accept new files. The plugin can start `ACTION_OPEN_DOCUMENT_TREE`, keep the folder's lasting permission, and make `mfa-provider.mfasync` in it (reusing a file of that name already there; one with content is refused by the turn-on check, an empty leftover is reused). Not yet shown to work with any cloud app.
- **Storing:** the URI is kept in the local vault with the rest of the sync settings, never in plain text outside it.
- **Reading and writing:** `StorageProvider` with `Guarantees { conditional_write: BestEffort, atomic_write: BestEffort }`. The version is the SHA-256 of the content (`Version::of_content`). Before a write the file is read again and compared with the version the merge started from; if it differs, the write is refused as a conflict. The write itself is made with `"wt"` (truncate), which is not atomic: an interrupted write can leave a damaged file. ADR-0019 already says nothing may depend on these promises; a damaged file is detected and reported by the format's checks, and the local vault is the safe copy.
- **Old reads:** a round always ends by reading the file back. If the read after our write is not our content, the round reports "the cloud app has not caught up", and nothing is lost: the next round merges again. Sync never treats an older file as a reason to overwrite newer data (the format's counters already warn about an older file).
- **Lost access** (URI revoked, file deleted, app uninstalled): reported as the file being unavailable, with the choice to pick the file again or turn sync off.

## Consequences
+ The same shell commands and screens as on a computer; only the dialog and the provider differ.
+ No new third-party dependency.
- Kotlin code that has to be tested on the phone; it cannot be tested by the automated tests alone.
- **A cloud app can still hand out an old copy.** Two devices syncing at nearly the same moment can overwrite each other's newest changes in the cloud; the next round restores them because every device merges instead of replacing, but a short window with an old file is possible.
- Google Drive and other apps are untested and may behave differently from OneDrive. Step 6 records the results.
