# ADR-0034: Sync targets: each folder syncs to its own file, on any provider

- Status: accepted
- Date: 2026-12-02 (accepted the same day: the user said "if we agree on this, you can start working on it", and the answers at the end were agreed in that exchange; say so if any should change)
- Related tasks: TASK-0037
- Refines: ADR-0018 (sync keys, secrets and merge rules), ADR-0029 (phone file access), ADR-0030 (folders), ADR-0032 (automatic sync)

## Context
(User request, 2026-12-02.) Work codes should sync to a file hosted at work, personal codes to a file on OneDrive, both from one app. The user first asked for "a per-code sync target"; after the options were laid out, they accepted syncing **folders** to different files, as long as each file can sit on a completely different provider.

Today a vault has one sync setup (`VaultData.sync: Option<SyncState>`): one sync id, one master key, one secret and one file location, kept in the local vault and never shared (ADR-0018). Every account and folder goes into that one file.

## Options considered
1. **A target per account.** Most flexible, but hard to see and to get right: one account of a folder could end up in another file than its folder.
2. **A target per folder (chosen).** A folder, the folders inside it and the accounts in it share one target. Accounts outside any folder follow a vault-wide default.
3. **Several separate vaults** (Work and Personal, each with its own password, switched in the app). Simpler and strongly separated, but the user would never see both sets in one list. Kept as the fallback if option 2 proves too costly.

## Decision (proposed)
Option 2.

### Targets
- A vault holds a **list of sync targets**. A target is what `SyncState` is today (sync id, master key, secret, last revision) plus a name the user gives it ("Work", "Personal") and **this device's location of the file**. The location is per device and local: a path on a PC (a network share is fine), a document address on a phone (ADR-0029). Nothing ties a target to a provider, so each target can live somewhere else.
- **Local only** is a target too: nothing assigned to it is ever written to a file.
- Each target has its own sync password, secret and master key. Turning one off never touches the others.

### Which records go where
- Every account and folder is assigned to one target. **Folders carry the assignment for everything inside them**; only a top-level folder can be given a target, and everything inside follows it. Accounts outside any folder use the vault's **default target** (a local setting, "Accounts outside folders sync to: ...").
- **The assignment is local, not part of the synced data.** A record exists in a sync file only if it belongs to that target, so a device that never joined "Work" never receives work records, and a work file never contains personal ones. When a device joins a target, every record that file brings is assigned to that target on that device.
- A record's file has no field saying which target it belongs to. The file *is* the target.
- **Many folders can share one target.** A target is a file with its own keys, not a folder. Example (the user's): Personal, Banking and Games all sync to "Private" (a file on OneDrive); Work syncs to "Work" (a file hosted by the employer); a Gov folder added later syncs to a third target at yet another location. Adding a target never changes the others.

### Moving between targets
Moving a folder (with its accounts) to another target **copies it under new ids into the new file and writes deletion markers for the old ids into the old file** (existing tombstone rules, ADR-0018). New ids avoid the case where one id is in two files and a device joined to both cannot tell which is current. The copy **keeps each record's creation date** (it is just a value), so nothing visible is lost; only the ids change. A folder can be moved again later, to any target or to Local only.

### Sync rounds
A round (ADR-0018, ADR-0032) runs **per target** and is independent: a work file that is unreachable does not stop the personal one. Automatic sync loops over the targets. The out-of-sync icon covers all targets; its detail names the target that is behind.

### Format
This needs a vault format **v3**, with a migration from v2 (ADR-0030's chain): the existing `SyncState`, if any, becomes the first target; every item is assigned to it; the default target is that target. A vault without sync migrates to "Local only". The sync file format itself does not change (a file is still one target's records).

### Leaving a target
Turning off a target asks what to do with its records on this device: keep them (they become local only) or remove them. The file itself is left alone.

## Consequences
+ Work and personal codes can sync through different providers, owners and passwords, from one list.
+ Existing users migrate with no change in behaviour: one target holding everything.
+ A leaked work file reveals nothing about personal codes.
- Larger than folders were: a new format version and migration, a sync service that handles a list of targets, a screen to manage them, and a "Sync to" choice in the folder editor.
- A move shows as a deletion plus a new folder on other devices that share the old target, and only as a new folder on devices that share the new one.
- A phone can only reach a work share that some document provider app exposes (ADR-0029 limit); that is outside the app's control.
- Many targets means many password prompts when joining a new device (one per target).

## Joining a target, and merging
- **A device that joins a target merges its records with what the file holds**, by the rules of ADR-0018: the union, the newest edit of an id wins, and an account identical to one in the file is not doubled. This holds for the first sync of a new device and for a device that already holds many codes.
- When a device joins its **first** target, that target becomes the default, and the device's folders and accounts outside folders are assigned to it (today's behaviour; the existing codes are merged into the file).
- When a device joins **another** target, its own records stay where they are; only what the file brings is assigned to the new target. Folders can be moved to it afterwards.

## Decisions on the questions raised while proposing
1. Moving keeps creation dates (new ids, same dates).
2. Accounts outside folders go to the default target, which is the first target a device joined; **Local only** if it has none; changeable in settings.
3. A nested folder follows its top-level folder (one rule).
4. Settings per target (automatic sync, interval) are **not** part of this step; ADR-0032's per-device settings stay. Revisit when a second real target exists.
