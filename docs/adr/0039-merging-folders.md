# ADR-0039: Merging two folders

- Status: accepted (user, 2026-12-03)
- Date: 2026-12-03
- Related tasks: TASK-0042
- Related ADRs: ADR-0018, ADR-0030, ADR-0034, ADR-0037

## Context
Folders created apart have different ids, so joining a sync keeps both ("Work" twice). A join already drops a local account that is identical to one in the file (type, issuer, account name, secret, parameters). Accounts that differ in a name, or were added on both devices after joining, stay twice.

## Decision (proposed)
- A folder offers **Merge into…**; the person picks the folder that stays. It keeps its name, look and sync target.
- Accounts and subfolders move into it; subfolders with the same name are merged the same way. The emptied folder is deleted with a deletion marker, so the merge syncs.
- Before anything changes, a preview lists what moves and the duplicates found.
- **Identical** accounts (everything a person can see and the secret equal): one is kept (older creation time, then smaller id), the other deleted.
- **Same type, secret and parameters but different names or notes:** shown side by side; the person picks one or keeps both. Keeping both is the default.
- **Different secrets** are never treated as duplicates. Secrets are never shown.
- Two folders with the same name at the same level get a hint offering the merge. Nothing merges by itself.
- Across sync targets, accounts take the target of the folder that stays, by the existing move between targets.

## Options not taken
- Merging folders with equal names automatically at join: they may be separate on purpose, and a wrong guess deletes things on every device.

## Consequences
+ One action instead of selecting, moving, deleting and hunting duplicates by hand.
- A deletion of a duplicate reaches every device.
