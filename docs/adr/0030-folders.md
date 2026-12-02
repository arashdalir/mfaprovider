# ADR-0030: Folders, and a versioned vault format with migrations (format v2)

- Status: accepted
- Date: 2026-12-02 (accepted the same day: the user answered its questions and asked for it to be built)
- Related tasks: TASK-0031
- Refines: ADR-0004 (vault payload), ADR-0018 (merge rules), ADR-0011 (versioning)

## Context
(User requests, 2026-12-02.) Accounts should be groupable, "like folders", each with an icon and a colour. The user then suggested restructuring the file and giving it a version, with a migration from every version to the next, so that even very old files can be brought up to date, and a v2 with folders can simply replace the old layout after an update. They also suggested that every object in the file has a **type**, which would even allow nested folders.

Today an account has `tags` (unused by the screens) and an optional `icon`; the list order is per device and is not synced. Folders must sync, so they merge by the same rules as accounts, and they must never put an account at risk.

## Options considered
1. **Additive fields in v1:** a `folders` list and an optional `folder` on accounts. Old readers keep what they do not know. No migration needed, but the layout keeps growing by patches.
2. **A new format version (v2) with typed records and a migration chain.** Chosen by the user.
3. **Tags with extra data.** Several groups per account, but colour and icon need a side table anyway.

For the shape of v2:
- **A. Containment:** a folder holds its children inside itself. Natural to read, but moving an account on one device while editing it on another changes two places, and merging the children lists of one folder becomes a special case.
- **B. A flat list of typed records with a `parent` pointer.** Chosen: merging stays "per record, the later edit wins".

## Decision (proposed)
Option 2, shape B.

### Format v2 (payload)
- The payload `"v"` becomes 2. Records live in one list, `"items"`, each with a `"type"`:
  - `"account"`: what an entry holds today, plus an optional `"parent"` (a folder id).
  - `"folder"`: `{ id, name, color, icon, parent?, created_at, updated_at }`.
- A record whose `"type"` this version does not know is kept and written back unchanged (as an unknown OTP type already is, ADR-0004). It is shown nowhere, and never lost.
- `parent` points at a folder. A missing parent (deleted elsewhere, or not yet arrived) means "no folder"; nothing needs repairing.
- **Nesting is allowed by the format.** The screens offer **one level** for now (the user's choice); nothing in the file has to change when nesting is switched on. If two devices move folders into each other, the cycle is broken by moving one of them (the one changed earlier) to the top.
- Icon: a name from a small built-in set shipped with the app, so nothing user-supplied is fetched or rendered as HTML. Colour: one of a fixed palette that works in light and dark. Both are short text so the sets can grow.

### Migrations
- **Every format version has a migration from the one before it** (v1 to v2, v2 to v3, and so on). Opening a file runs the chain from its version up to the current one, in memory.
- A migration is a pure function with tests built from a **sample file of that version that is committed and never changed**, so old versions stay testable forever.
- The migrated vault is written back as the current version on the next save. **Before that first save, the old file is kept as a copy beside the vault** (`vault.mfa.v1.bak` for a version 1 vault; one copy per old version, and the oldest is never replaced). If the copy cannot be made, nothing is saved. (An earlier draft of this ADR and the v1 spec said the storage layer already kept a backup. It did not; it only wrote atomically. This is the fix.)
- A file with a **higher** version than the app knows is refused and never rewritten (existing rule). There is no migration downwards; the app says "update the app".
- v1 to v2: every entry becomes an `account` item in the same order; there are no folders yet.

### Merge
Records merge by id, the later `updated_at` wins, exactly as accounts do. A folder id is a UUID like an account id, so **the existing tombstone list also serves folders**: deleted on one device and edited earlier on the other is deleted; edited after it was deleted elsewhere it comes back. **Deleting a folder never deletes accounts**: its accounts move to the folder's parent (or to no folder). Moving an account is an edit of the account, so the later of "moved here" and "moved there" wins. The order of folders and of accounts inside them stays per device (ADR-0018).

### Screens (the user's answers)
- One folder per account; folders may not yet contain folders on screen.
- **A folder is a screen:** the list shows the folders first and then the accounts that are in no folder; tapping a folder opens only its accounts; back returns to the folder list.
- **Cards:** an account and a folder share one card look. An account's card shows the issuer and account name (larger and bolder than today), its code and its actions. A folder's card shows its icon in its colour, its name, how many accounts it holds and an edit button.
- **Search** covers both: it matches folder names, and the accounts inside folders (names, issuers). A result list shows folder cards that match and account cards that match, each account naming the folder it is in; tapping a folder result opens it.

## Consequences
+ One mechanism for folders and accounts (ids, tombstones, merge by date), so little new merge code.
+ A typed list can take new kinds of records later without another redesign.
+ Old files migrate by themselves after an update, and the chain keeps even very old versions readable.
- The vault format and the sync file's vault part must be documented as v2 (`docs/specs/vault-format-v2.md`, update of the sync spec), with golden vectors for both versions.
- A device on an older version cannot open a v2 vault or v2 sync file; it is told to update. **See the open question.**
- Two devices that create a folder with the same name make two folders. They are not merged by name.

## Devices on different versions (the user's answer, 2026-12-02)
A warning on every sync would not help, because it would repeat until the last device is updated. So **an older device simply refuses a newer file**: it says that the file is newer and that the app must be updated, and it changes nothing (existing rule: never rewrite a file with a higher version). Its own local vault keeps working. A v2 device writes v2 to the sync file without asking. The message names the version needed, so it needs the file header to say which version the file is (it already does).

This makes a way to **update the app on every device** more important; see ADR-0031 (to be written) and the notes in TASK-0033.
