# TASK-0031: Folders (format v2 with migrations), cards and search across both

- Status: in-progress
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0030 (proposed), ADR-0004, ADR-0011, ADR-0018

## Goal
The user can make folders, give each a name, an icon and a colour, put accounts into them, and see the list as cards, folders first. The vault file moves to a typed v2 layout with a migration from every older version, so existing vaults upgrade by themselves. Search finds folders and the accounts inside them.

## Acceptance criteria
- [x] ADR-0030 accepted by the user (2026-12-02: answered its questions and asked for it to be built).
- [x] Core: v2 payload (typed `items`, `parent`), migration chain v1 to v2 with the committed v1 golden file; v2 golden file; spec `vault-format-v2.md`.
- [x] Core: folder operations (add, edit, put an account in, delete without deleting accounts) and merge of folders with tests; a cycle of folders is broken the same way on every device.
- [~] Sync file spec updated (`sync-format-v1.md`: vault part v2, older devices refuse). `docs/sync.md` still to say it.
- [x] Shell commands and UI: make, rename, icon and colour, delete, move an account (the account editor has a Folder choice); cards shared by folders and accounts (badge, bold title); folder screen (folders first, then loose accounts; tap opens; back returns); search across folder names and the accounts inside folders, naming the folder.
- [x] Before the first save of an older-format vault the old file is kept beside it (`vault.mfa.v1.bak`), found missing while checking: the storage layer had kept no backup, contrary to what ADR-0011 and the v1 spec said.
- [ ] Docs: user guide mentions folders.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user ("a grouping feature, maybe like folders, with an icon and a colour").
- 2026-12-02: Answers: one folder per account, built-in icons, a folder is a screen (folders first, then loose accounts). Nesting: the user first said no, then suggested typed objects that would allow it; ADR-0030 allows nesting in the format and keeps one level on screen.
- 2026-12-02: The user asked for a versioned format with a migration from each version, so v2 replaces the v1 layout and old files migrate after an update.
- 2026-12-02: Search must cover folders and their contents; accounts and folders share a "card" look; account names larger and bolder (done in TASK-0032).
- 2026-12-02: Devices on different versions: no warning and no upgrade prompt; an older device refuses the newer file with an "update the app" message and changes nothing; a v2 device writes v2 at once (user's decision). Needs a way to update apps: TASK-0033.
- 2026-12-02: The user asked whether folders can be password-protected. Two meanings: a screen lock only (re-ask for the device password), or real encryption of the folder with its own password (its own key; needs a design: merging encrypted records, search, forgotten password). Not decided; to be an ADR after the plain folders work. The v2 typed records leave room for it.
- 2026-12-02: Folder protection is stepped (user): first (a), a screen lock set in the folder's settings (a flag on the folder that syncs; opening it asks for the device password again; its accounts stay out of the main list and out of search while locked; it is a screen barrier, not encryption); later, if needed, (b) a checkbox "even more secure, with its own password" with a clear warning (own key, forgotten password means lost codes, no search inside). For (b) sync would carry each record as a plain envelope (id, type, parent, date) around a sealed body, so devices merge by date without the folder key. Only (a) is planned now.

## Progress log (append-only, dated)
- 2026-12-02: Task and ADR-0030 (proposed) written. No code yet.
- 2026-12-02: Core done and tested (mfa-core 276 + merge tests; workspace clippy clean): `Folder`, `Entry.folder`, `VaultData.folders` and `unknown_items`; `migrate.rs` (v1 to v2); `payload.rs` (typed items, both versions read, v2 written); `folders.rs`; merge with folders; session wrappers; v1 golden kept as migration fixture, v2 golden added; `docs/specs/vault-format-v2.md`.
- 2026-12-02: Shell and UI done and tested (shell 199, UI 326, workspace lint clean): commands list/add/edit/delete folder and put-in-folder; `FolderCard`, `FolderForm`, folder looks (13 icons, 9 colours), folder-aware search; account names larger and bolder. **Found and fixed:** no backup existed before a migration; `Storage::keep_copy`, `FileStorage` writes `vault.mfa.v1.bak` once, the session asks before the first save (and before a password change), and does not save if the copy fails. A sync payload from a newer app is now reported as "needs a newer version of the app", not as damage.
- 2026-12-02: Not yet done: a folder lock (a), the account list inside a folder cannot be reordered across folders, a new account is not put in the open folder automatically, `docs/sync.md` says nothing yet about folders and versions, nothing tried on a device.
- 2026-12-02 02:19: Installed on the phone over USB (over the existing app, vault untouched, not unlocked). Launched once with the phone locked: the page loaded, the plugins started (the unlock screen asked the keystore for the fingerprint by itself, as designed), no crash in the log; the process then exited cleanly because the phone was locked. Nothing about folders, the menu or About has been tried by a person yet.

## Next step
Try it on the phone and the PC (a real vault, with the backup in place); then `docs/sync.md`; then the folder lock (a).
