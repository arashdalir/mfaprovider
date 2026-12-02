# Vault format, version 2 (payload)

Normative for the vault payload from app version 0.0.2 on (ADR-0030). **Status:** accepted with ADR-0030 (2026-12-02). The container (header, keys, encryption, padding, KDF bounds) is **unchanged from [version 1](vault-format-v1.md)**: only the payload inside the encrypted body is new, and the payload's `"v"` says which layout it has. The sync file carries the same vault part ([sync-format-v1.md](sync-format-v1.md)), with its own `"v"` (which stays at 2 when only the local payload changes: see [vault-format-v3.md](vault-format-v3.md)).

## Payload (CBOR, RFC 8949; text keys, deterministic order)
```
{ "v": 2,
  "created_at": <unix ms>, "updated_at": <unix ms>,
  "items":      [ Item, ... ],
  "tombstones": [ { "id": <16 B>, "deleted_at": <unix ms> }, ... ] }

Item   = Account | Folder | <a record of another type>

Account = { "type": "account", "id": <16 B UUID>, "otp_type": text, "issuer": text,
            "account": text, "secret": <bytes>, "params": { text: text }, "icon": text (optional),
            "tags": [text], "notes": text, "parent": <16 B folder id> (optional),
            "created_at": <unix ms>, "updated_at": <unix ms> }

Folder  = { "type": "folder", "id": <16 B UUID>, "name": text, "color": text, "icon": text,
            "parent": <16 B folder id> (optional),
            "created_at": <unix ms>, "updated_at": <unix ms> }
```
- Every item has a text `"type"`. A reader that does not know a type keeps the whole record and writes it back unchanged; an item without a `"type"` is invalid.
- The writer puts folders first, then accounts in display order, then records of unknown types in the order read. The list order of **accounts** and of **folders** is the per-device display order (not shared by sync).
- `parent` names a folder. A parent that is not there (deleted elsewhere, or not yet arrived) means "no folder". Nothing needs repairing.
- **Folders:** `name` is 1 to 64 characters, trimmed, without control characters. `color` and `icon` are short lowercase tokens (`a-z`, `0-9`, `-`, at most 32 characters); the screens offer a fixed palette and icon set and fall back to a default for a name they do not know.
- **Nesting** is allowed by the format; the screens offer one level. A folder may not be inside itself or inside a folder it holds when edited; if two devices produce such a loop, the merge puts the folder of the loop that was changed first at the top, the same way on every device.
- **Unknown fields** on the payload, on accounts and on folders are preserved, as in version 1.
- A payload `"v"` higher than the reader supports: refuse to open, never rewrite.

## Merge (sync)
By id: the later `updated_at` wins; a deletion marker beats an edit that is not later than it. Folders and accounts share the one `tombstones` list, because their ids are UUIDs of the same kind.
- Deleting a folder **never deletes accounts**: what it held moves to its parent, or out of all folders; those accounts and folders get a new `updated_at`.
- Moving an account into or out of a folder is an edit of the account.
- Records of unknown types cannot be merged: those of both copies are kept, once each.

## Migrations
Every version has a step that turns the one before it into it; opening a file runs the steps from its version up to the current one, in memory, on the decoded map. The migrated vault is written back as the current version on the next save. **Right before that first save the old file is kept beside the vault as `<name>.v<old version>.bak`** (for example `vault.mfa.v1.bak`); an existing copy is the older one and is never replaced, and if the copy cannot be made nothing is saved. Changing the device password counts as a save. A sync file is not copied: its older versions are the cloud service's to keep. A file of a **higher** version is refused and never rewritten. There is no migration downwards.

| From | To | What the step does |
|---|---|---|
| 1 | 2 | Each entry of `entries` becomes an `items` record with `"type": "account"`, in the same order; there are no folders. An entry that already has a field named `type` stops the migration (an error, never a guess). |

Each step is tested with a sample file of its source version that is committed and never changed (`core/mfa-core/tests/golden/`): `vault-v1.bin` opens as the same accounts without folders, `vault-v2.bin` pins this layout byte for byte.
