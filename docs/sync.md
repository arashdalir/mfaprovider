# Sync: how your accounts get to your other devices

> **Status: unfinished, on computers only.** The app can turn sync on, join, sync when you press a button, show the sync secret and turn sync off. These screens pass automated tests but **have not yet been tried with a real file in the running app**. **Not built yet:** syncing by itself, phones, changing the sync password, a new master key, repairing or moving the file, and finding conflicted copies. Sections below that need these say so. The design ([ADR-0018](adr/0018-sync-keys-secrets-and-merge-rules.md)) and the [file format](specs/sync-format-v1.md) are accepted; nothing here has had a security review.

Add an account on one device and it appears on the others. There is no mfa-provider server: your devices share one **encrypted file** that you place where your own cloud app (or Syncthing, or similar) carries it between them. Sync is off until you turn it on.

```mermaid
flowchart LR
    subgraph PC
        V1["Local vault<br/>(device password)"]
    end
    subgraph Cloud["Your cloud folder"]
        S[("Sync file<br/>encrypted")]
    end
    subgraph Phone
        V2["Local vault<br/>(device password or fingerprint)"]
    end
    V1 <-->|read, merge, write| S
    S <-->|read, merge, write| V2
```

Each device keeps its own complete vault, so your codes work offline and survive the loss of the sync file.

## The secrets, and what each one does

| Name | What it is | Who knows it | What it opens |
|---|---|---|---|
| **Device password** | You choose it, one per device (they may differ) | You | The vault on that device |
| **Sync password** | You choose it, at least 12 characters and rated at least "Fair" | You | With the sync secret: the sync file, when a device joins |
| **Sync secret** | Random, made by the app | Your joined devices and your recovery sheet | With the sync password: the sync file, when a device joins |
| **Master key** | Random, made by the app; you never see it | Your joined devices | The contents of the sync file |
| **Vault key** | Random, one per device; you never see it | That device | That device's vault |

### Which password decrypts the sync secret?
**None, in the cloud: the sync secret is not in the sync file at all.** It is an *input*. The sync password and the sync secret together make the key that unlocks the master key.

On a device that has joined, the secret and the master key are stored inside that device's encrypted vault. Your **device password** (or fingerprint) opens the vault, and so gives the app both. That is why you do not type the sync password every day.

```mermaid
flowchart TD
    P["Sync password"] -->|slow: Argon2id| X["stretched password"]
    X --> K["unlock key"]
    SS["Sync secret<br/>(never in the file)"] -->|combine: HKDF| K
    K -->|decrypts| W["master key, locked in the file header"]
    W -->|decrypts| B["your accounts, in the file body"]

    DP["Device password or fingerprint"] -->|opens| LV["Local vault"]
    LV -->|holds| SS2["master key and sync secret"]
    SS2 -.->|reads and writes| B
```

## Using sync
On a computer, press **Sync** above your account list.

### Turn it on (first device)
1. Press **Turn on sync…** and choose where the sync file goes, in a folder your cloud app carries.
2. Choose a sync password. A long passphrase that you use nowhere else is best. One rated below "Fair" is refused ([ADR-0024](adr/0024-password-strength-meter.md), proposed); aim for "Strong", because whoever gets the file and the secret can keep guessing.
3. The app shows the sync secret. Save your **recovery sheet** (see below), tick that you have, and press **Turn on sync**. Only now is the file written. If the app locks before that, for example because you minimise it, start again: you get a new secret.

### Add another device
You need three things: **the file**, **the sync secret** and **the sync password**.
1. On the new device press **Join a sync file…**, and pick the sync file.
2. Type the sync secret from your recovery sheet, or as a device that has already joined shows it (**Show sync secret…**, which asks for its device password first). Scanning its QR code is not built yet.
3. Type the sync password.
4. Check the preview of what will be combined, and press **Join**. The app then syncs once.

The new device keeps its own password and fingerprint unlock. Accounts that are identical on both sides are not doubled.

### Syncing
Sync **does not run by itself yet**. Press **Sync now** after changing accounts, and on each other device to receive the change. Allow your cloud app time to carry the file.

### The recovery sheet
It is your own record of the sync secret. The app shows the secret as text and as a QR code but cannot print or save it yet, so write it down. It holds **no password**. Keep it offline, away from the sync password, like a spare key. **If you lose all your joined devices and the sheet, nobody can open the sync file**, not even with the right password.

### Changes that ask for the device password
*Of these, the app so far offers showing the secret and turning sync off. Turning sync off keeps your accounts on that device and does not delete the file.*

Showing the sync secret, changing the sync password, creating a new master key, repairing the sync file, moving it and turning sync off ask for your **device password** again ([ADR-0020](adr/0020-device-password-before-changing-sync.md), [ADR-0025](adr/0025-device-password-before-moving-the-sync-file.md)). A fingerprint does not replace it. A repair is offered only for a missing or damaged file and asks for the sync password twice, because a broken file offers nothing to check it against.

## Password managers
The app names each secret, so a password manager can keep them apart ([ADR-0021](adr/0021-password-manager-names.md), proposed). The sync screens show the two sync names where you type the sync password or the secret.

| Secret | Name (the "user name" of the entry) |
|---|---|
| Device password | `mfa-provider device password (…)`, ending in the kind of device and a short code: one per device |
| Sync password | `mfa-provider sync password` |
| Sync secret | `mfa-provider sync secret` |
| Password of an imported ZIP file | `mfa-provider ZIP file password` |

- **Phone:** whether your password manager offers to save or fill these has not been tried yet.
- **Windows:** the app's window does not offer to save passwords, and browser extensions do not reach it. Copy the entry from your manager by hand.
- **Think before keeping the sync secret and the sync password in the same manager.** Whoever gets into it has both, and with the sync file that is everything. The secret still protects you if only the file leaks. Keeping the secret on the recovery sheet alone is the stricter choice.
- Do not make a password manager your **only** copy if its second factor is a code in this app: you could be locked out of both.

## How changes are combined
| Situation | Result |
|---|---|
| Both devices added accounts | Both get all of them |
| The same account was edited twice | The later edit wins |
| Deleted on one, edited earlier on the other | Deleted |
| Edited after it was deleted elsewhere | It comes back |
| Counter-based (HOTP) account used on both | The higher counter is kept |
| You reordered your list | Stays on that device only |

"Later" is judged by each device's clock, so keep clocks set automatically.

## Keeping it safe

### If someone gets a copy of the sync file
They need the sync secret **and** the sync password. The secret is 128 random bits, far too many to guess, so the file alone is not enough even if your password is weak. They can see that it is a sync file, an identifier, the key-derivation settings and its approximate size.

| What the attacker has | Can they read your accounts? |
|---|---|
| The sync file only | No |
| File and sync password | No (the secret is missing) |
| File and sync secret (for example a found recovery sheet) | Only by guessing the sync password: its strength matters here |
| File, secret and password | Yes |
| A joined device whose vault they can open | Yes |

### If someone can change the file
*The app cannot yet repair the file or change the sync password.*

They can delete it, damage it or put back an old version. They cannot read it or slip in accounts without the master key.
- A damaged or altered file is reported and **not** overwritten. Your local vaults are intact; you can write a fresh sync file.
- A missing file is reported and not silently recreated.
- If the file is older than one a device has already seen, that device warns you. A device that is just joining cannot know this.
- A device writing from an old copy can bring an old sync password back. After you change the password, the device you changed it on warns you if that happens before it has read the new one from the file again; change the password once more to put it right. Once it has read the new one it stops watching, and your other devices do not give this warning.

### Changing the password or the master key
*Neither is in the app yet.*

| You want to | Use | Effect |
|---|---|---|
| Change the password as routine | **Change sync password** | Other joined devices carry on |
| React to a leak or a lost device | **Create a new master key** | New secret, new file location; every other device joins again |

Changing only the password is **not** enough after a leak: cloud services keep old versions, and the old password with the secret opens an old version and reveals the same master key.

### After a compromise
*Step 2 needs a new master key, which the app does not offer yet. Until it does, turn sync off on every device, then turn it on again with a new file and a new sync password: that also makes new keys.*

1. Secure your cloud account: new password, sign out other sessions.
2. Create a new master key, with a new sync password, in a new file. Join your devices again. Delete the old file and, if your cloud service allows it, its old versions.
3. **If the attacker may have opened the file or a device, set up two-factor authentication again on each service.** A new key protects only what is written from now on; it does nothing about secrets already read. Start with email, your password manager, banking and the cloud account.

### Advice
- Give your cloud account a strong password and two-factor sign-in. **Do not keep the only way into that account inside this app**: save its recovery codes elsewhere, or you could be locked out of your own sync file.
- Keep your account passwords somewhere other than where you keep these codes, so one leak does not give away both factors.

## Limits
- Sync is only as quick as your cloud app, and is not instant.
- One lost or compromised device means a new master key for all.
- Order of the list is not synced.
- Android with OneDrive: a first, small test (one phone, one run) could pick a file, keep access after a restart, and write changes that reached a PC. **The first read after a restart returned an old copy**; the next one was current. So a phone may briefly work from old data; changes made on each device are still combined at a later sync. Google Drive and other apps have not been tested.

## Roadmap
Following [ADR-0008](adr/0008-sync.md): (1) a file you choose, in a synced folder; (2) WebDAV; (3) direct Google Drive and OneDrive support. Only phase 1 is designed in detail. Progress: [TASK-0017](tasks/open/0017-vault-sync.md).
