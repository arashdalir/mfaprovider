# ADR-0036: Sync before locking, and no sync while locked

- Status: superseded by ADR-0038 (never accepted)
- Date: 2026-12-03
- Related tasks: TASK-0034
- Related ADRs: ADR-0003, ADR-0016, ADR-0027, ADR-0032 (refines its "never in the background" rule)

## Context
Automatic sync (ADR-0032) runs only while the vault is unlocked. A change made a moment before the app is locked or leaves the screen may not be in the file yet; on a phone, the app locks the moment it leaves the screen (ADR-0003). The user asked (2026-12-03) how Android could sync in the background without a security risk, and whether unlocking and locking can be forced to sync: sync after unlocking, and before locking.

What a round needs: the sync master key and sync secret (to open and write the file) and the decrypted accounts (to merge). All of it is inside the vault, which only the device password (or biometrics) opens (ADR-0027). The sync file holds every account, encrypted with the sync keys.

## Options considered
1. **Background sync with its own key kept outside the vault** (Android WorkManager and a Keystore key). Rejected. A key that opens the sync file without the device password makes the file's confidentiality depend on the phone's Keystore, not on the password: a stolen phone, or a debugger on a rooted one, gets every account. It removes what ADR-0027 added. It would also need the vault key to merge, or a second store of decrypted accounts.
2. **Background fetch only:** a worker with a Keystore key that stores the new ciphertext for the next unlock to merge. Rejected as pointless: the key still opens the file, and unlocking already starts a round that takes seconds, so it saves nothing worth that risk.
3. **Keep the vault unlocked while the app is in the background.** Rejected: it ends the lock-on-background rule (ADR-0003).
4. **Sync before locking, for a short, bounded time** (this ADR). The keys are used only by a round that is already under way, for a few seconds, then the vault locks.
5. **Do nothing:** changes made within seconds before leaving wait for the next unlock.

## Decision (proposed)
Option 4, with these rules:
- **After unlocking:** a round starts at once (already so, ADR-0032). The screens do not wait for it; they show the vault as it is on this device and update as the round brings changes.
- **Before locking, only when it matters:** if sync is on, automatic sync is on, the device has changes not yet synced, and the last round did not fail (a target that is down is not waited for), a round runs first. Otherwise the vault locks at once, as today. Most locks are instant because the round after the last edit already ran.
- **Which locks wait:** the Lock button, and the app leaving the screen. **Not** the idle timeout, device sleep or suspend, or a lock the user did not ask for (a damaged state, a panic): those lock at once.
- **Lock button:** the page covers the screen with "Syncing, then locking…" and asks for the round; the vault locks when it ends or after the limit.
- **Leaving the screen:** the shell keeps the vault unlocked for the round only. **Coming back during that time locks it at once** (no round is finished for the person who returns). The limit is **10 seconds** from leaving, on both the monotonic and the wall clock, checked by the shell's ticker and again on return, as the file-picker excuse is (ADR-0017). When the round ends, or the limit passes, the vault locks, whatever the round was doing: its next step finds the vault locked and stops.
- **No new keys and no new place for them.** Nothing is stored outside the vault. The only change is that the keys stay in memory a few seconds longer, with the app not showing.

## Consequences
+ A change made just before leaving usually reaches the file; syncing before locking and after unlocking needs no new storage of keys.
+ Locking stays instant when nothing is waiting, and when the cloud is down.
- For up to 10 seconds after leaving the screen, the keys stay in the app's memory. If Android freezes the process in that time, they stay there until the app is next on the screen (when the check locks it), or the process is killed. Before this, they were wiped the moment the app left. This is the same kind of exposure as ADR-0017's file-picker excuse and is the cost of this decision. A device whose memory can be read while the app is frozen can read the keys during those seconds, but not afterwards.
- Android may stop a background process within seconds; the round is best effort and the changes are never lost (they are saved on the device and go out at the next unlock).
- Real background sync stays out. A phone receives changes when its app is next opened and unlocked, a few seconds after.
- Not covered: the idle lock and suspend, which can leave a change unsynced if a round had failed.
