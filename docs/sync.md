# Sync: how your accounts get to your other devices

> **Status: unfinished.** The app can turn sync on, join, sync when you press a button, show the sync secret and turn sync off, on computers and on Android phones. These screens pass automated tests but **have not yet been tried with a real file in the running app** (on a phone, the file access is new and untested with any cloud app). Sync also runs by itself while the vault is unlocked (see "Automatic sync"). **Not built yet:** syncing while the vault is locked or the app is in the background (by design, see below), changing the sync password, a new master key, repairing or moving the file, and finding conflicted copies. Sections below that need these say so. The design ([ADR-0018](adr/0018-sync-keys-secrets-and-merge-rules.md)) and the [file format](specs/sync-format-v1.md) are accepted; nothing here has had a security review.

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
Press **Sync** above your account list. On a computer you choose the file in the usual file dialog; on a phone, in the system's file picker, where your cloud app (for example OneDrive or Google Drive) offers its folders.

### Turn it on (first device)
1. Press **Turn on sync…** and choose where the sync file goes, in a folder your cloud app carries. On a phone the picker creates an empty file first; if you stop before the last step, delete that empty file yourself. **OneDrive does not offer "create a file" to other apps, so it is missing from that list.** For OneDrive, make an empty file named `mfa-provider.mfasync` in the folder yourself (for example on your computer), wait until it has synced, then press **Use an empty file I made…** and pick it. A file that holds only blank space is fine; one that holds anything else is refused.
2. Choose a sync password. A long passphrase that you use nowhere else is best. One rated below "Fair" is refused ([ADR-0024](adr/0024-password-strength-meter.md), proposed); aim for "Strong", because whoever gets the file and the secret can keep guessing.
3. The app shows the sync secret. Save your **recovery sheet** (see below), tick that you have, and press **Turn on sync**. Only now is the file written. If the app locks before that, for example because you minimise it, start again: you get a new secret.

### Add another device
You need three things: **the file**, **the sync secret** and **the sync password**.
1. On the new device press **Turn on sync…**, then **Join an existing sync file…**, and pick the sync file.
2. Type the sync secret from your recovery sheet, or as a device that has already joined shows it (**Show sync secret…**, which asks for its device password first). Scanning its QR code is not built yet.
3. Type the sync password.
4. Check the preview of what will be combined, and press **Join**. The app then syncs once.

The new device keeps its own password and fingerprint unlock. Accounts that are identical on both sides are not doubled.

### Syncing
### Automatic sync
While the vault is unlocked, a round runs by itself:
- a few seconds after you stop changing things (several edits make one round),
- when you unlock, and when you come back to the app,
- every 1, 5, 15 or 30 minutes (default 5), to pick up what other devices wrote.

Only one round runs at a time. A failure is quiet: the Sync screen shows when sync last worked and what has gone wrong since when, and the next try waits 1, 2, 4 … up to 30 minutes. **Sync now** always works and starts the waiting over. Warnings of a round (an older file than seen, an old sync password coming back) stay on the Sync screen until you press "I have seen this". The setting (on by default, and the interval) belongs to the device, not the vault.

An icon beside **Lock** appears while sync is on and either automatic sync is off or this device has changes that are not synced yet (including since unlocking, until the first round worked). Press it to see why.

**Locked or in the background, nothing syncs.** The keys a round needs exist only while the vault is unlocked, and the vault locks when the app leaves the screen (so on a phone, rounds happen while the app is open). Changes are normally synced a few seconds after you make them, so they are usually in the file before you leave. If you leave within those seconds, they are saved on the device and sent after the next unlock. Press **Sync now** and wait for it before leaving if you need a change on another device at once. Allow your cloud app time to carry the file.

### Several sync files: work and private apart
([ADR-0034](adr/0034-sync-targets.md).) A device can use more than one sync file, each called a **sync target**, each with its **own** sync secret and sync password and on its own provider: your private codes can go to OneDrive while your work codes go to a file your employer hosts, and a government folder later to a third place.
- Under **Sync**, press **Add another sync…**, then choose a new file (new keys) or **Join an existing sync file…**. Each target has a name (**Rename…**); new ones are called "Sync", "Sync 2" and so on until you rename them.
- **A folder is kept in one target.** Choose it when you make or edit the folder (**Keep in**): any target, or **This device only**. Everything in the folder, and in folders inside it, goes with it. A record is written to the file of its target and to no other, so a leaked work file reveals nothing about your private codes.
- **Accounts outside folders** follow the **default** target, the first one you joined. **Make default** changes that without moving anything that already has a place.
- **Moving a folder to another target** makes a copy in the new file (new ids, same creation dates) and records the old ones as deleted in the old file: a device that only uses the old target sees the folder disappear, one that uses the new target sees a new folder.
- **Joining a target** combines its file with the codes this device already keeps for it, as for any join. The first target you join takes all the codes the device had; a later one brings in only what its file holds. Folders can be moved to it afterwards.
- **Sync now** syncs every target in turn. If one cannot be reached (a work share that is offline), the others are still synced and the one that failed is named.
- **Turn off sync** works on one target, asks for the device password, and asks what to do with that target's codes on this device: **keep them on this device only**, or **remove them**. The file itself is not deleted.
- A phone can only reach a work share that some document provider app exposes ([ADR-0029](adr/0029-android-sync-file-access.md)); that is outside this app's control. Joining a second target means typing its secret and password too, once per target and device.

### The recovery sheet
It is your own record of the sync secret. The app shows the secret as text and as a QR code but cannot print or save it yet, so write it down. It holds **no password**. Keep it offline, away from the sync password, like a spare key. **If you lose all your joined devices and the sheet, nobody can open the sync file**, not even with the right password.

### Changes that ask for the device password
*Of these, the app so far offers showing the secret and turning sync off, for one target at a time. Turning sync off does not delete the file.*

Showing the sync secret, changing the sync password, creating a new master key, repairing the sync file, moving it and turning sync off ask for your **device password** again ([ADR-0020](adr/0020-device-password-before-changing-sync.md), [ADR-0025](adr/0025-device-password-before-moving-the-sync-file.md)). A fingerprint does not replace it. A repair is offered only for a missing or damaged file and asks for the sync password twice, because a broken file offers nothing to check it against.

## Password managers
The app names each secret, so a password manager can keep them apart ([ADR-0021](adr/0021-password-manager-names.md), proposed). The sync screens show the two sync names where you type the sync password or the secret. Where the app shows the sync secret (when you turn sync on, and under **Show sync secret…**), a form of its own holds it, so that your manager can offer to save it: press **Save in my password manager**. Whether the manager offers to save has not been tried yet.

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
- Which target a folder is kept in is **not synced**: it is each device's own choice (a device that has not joined a target keeps what that file brings in that target only when it joins it).
- A sync file's records of a kind this version does not know are kept by the default target only.
- Android with OneDrive: a first, small test (one phone, one run) could pick a file, keep access after a restart, and write changes that reached a PC. **The first read after a restart returned an old copy**; the next one was current. So a phone may briefly work from old data; changes made on each device are still combined at a later sync. Google Drive and other apps have not been tested.
- On a phone the system cannot write over one known version of the file, and a write is not all-or-nothing ([ADR-0029](adr/0029-android-sync-file-access.md)). After writing, the app reads the file back; if the cloud app hands out something else, it says so and you sync again a little later. A damaged file is reported, not trusted, and your local vault is untouched.
- If the cloud app takes access back or the file is deleted, sync reports that the file cannot be reached; choose the file again or turn sync off.

## Roadmap
Following [ADR-0008](adr/0008-sync.md): (1) a file you choose, in a synced folder; (2) WebDAV; (3) direct Google Drive and OneDrive support. Only phase 1 is designed in detail. Progress: [TASK-0017](tasks/open/0017-vault-sync.md).
