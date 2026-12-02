# Vault format, version 3 (local payload)

Normative for the **local** vault payload from the app version that introduces sync targets (ADR-0034). **Status:** accepted with ADR-0034 (2026-12-02); phases 1 and 2 of TASK-0037 (the list of targets, and where each record is kept) are implemented. The container is unchanged from [version 1](vault-format-v1.md). Everything else in the payload is as in [version 2](vault-format-v2.md).

## What changed from version 2
The device's one sync setting, `"sync"`, becomes a **list**, `"syncs"`, one entry per sync file this device has joined (a "sync target"), and each entry gets a `"name"`:

```
{ "v": 3,
  ...everything of version 2...,
  "syncs": [ SyncTarget, ... ]   (absent while sync is off) }

SyncTarget = { "name": text,                    (new: what the user calls it; "Sync" until chosen)
               "sync_id": <16 B>, "master_key": <32 B>, "sync_secret": <16 B>,
               "provider": { "kind": text, "settings": { text: text } },
               "highest_revision": <int>,
               "password_change": { ... } (optional) }
```
- `syncs` lives only inside the encrypted local vault. It is never part of a sync file, an export or another device's vault (ADR-0018): a sync file that holds a `syncs` (or the old `sync`) is refused.
- The first entry is the device's **default** target. Until the later phases of ADR-0034 it is the only one used.
- Unknown fields inside a target are refused, as before (a lost secret setting would be worse than a refused file).

## Where records are kept
```
"placements": [ { "id": <16 B>, "target": <16 B> (absent = this device only) }, ... ]   (absent while nothing is placed)
```
- Local to the device, like `syncs`: never in a sync file, an export or another device's vault; a sync file that holds `placements` is refused. Added without a new version, as an optional field.
- A record is kept where its own placement says; a record without one follows the folder it is in (a nested folder follows its top-level folder), and an account or folder with neither follows the **default target**, the first entry of `syncs`. A placement naming a target this device has not joined means "this device only".
- A record is written to the file of its target only. Deletion markers are written to every file (an id says nothing about what it was).
- Records of a type this version does not know travel with the default target only.

## The sync file does not change
The sync file's payload stays at `"v": 2`: it holds only shared data, which version 3 did not change, so a device on version 2 can still read what a version 3 device writes. See [sync-format-v1.md](sync-format-v1.md).

## Migration from version 2
A pure step on the decoded map: if `"sync"` exists it is removed and becomes `"syncs": [ the same map plus "name": "Sync" ]`; a vault without sync has nothing to move. A `sync` map that already has a `name` is refused rather than guessed at. Everything else about migration (the chain, the copy `vault.mfa.v2.bak` kept before the first save, refusing a higher version) is as in version 2. The committed `tests/golden/vault-v2.bin` is the fixture for this step; `vault-v3.bin` pins the current bytes.
