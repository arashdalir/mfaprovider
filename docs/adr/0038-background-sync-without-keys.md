# ADR-0038: Sync around a short visit: fetch without keys, merge at unlock, upload when leaving

- Status: accepted (user, 2026-12-03: "i agree with our plan")
- Date: 2026-12-03
- Related tasks: TASK-0034, TASK-0040, TASK-0041
- Related ADRs: ADR-0003, ADR-0018, ADR-0019, ADR-0032; supersedes ADR-0036 and the wait screen of ADR-0037

## Context
On a phone the usual visit lasts about ten seconds: unlock, copy a code, leave. The vault locks on leaving, which interrupts a round. A wait screen before the codes (ADR-0037) would get in the way of every visit. Keeping the vault unlocked in the background (ADR-0036) keeps keys in memory, and a one-time key does not reduce that: in memory it is dumped with the rest, and in the hardware key store it opens the vault without the device password.

## Decision
- **No wait screen.** The codes show at once. The look of ADR-0037 runs behind them; if a source has changes they are merged and a notice says so.
- **Upload when leaving.** If there are changes not yet in a file, the upload file is sealed with the sync keys at the moment of locking, without network access. The vault then locks at once; there is no grace period. The sealed file is written afterwards, only over the version it was made from. If that version has changed, or the write cannot happen, the sealed file is dropped and the changes go up at the next unlock through a normal, merging round.
- **Fetch without keys.** A background task copies each sync file, unchanged and still encrypted, into the app's private storage. No key is needed or kept for it.
- **Merge at the next unlock** from the stored copy first, then a normal round.

## Consequences
+ No key stays in memory or outside the vault after locking. The files at rest are encrypted exactly as in the cloud (ADR-0018).
+ A visit without changes locks at once and interrupts nothing.
- Android may freeze the app before the upload ends; it then happens at the next unlock. A system background worker is added only if real use shows this matters.
- Background fetching runs no more often than Android allows (about 15 minutes), needs a network, and depends on the cloud app giving the file to a background task; that is to be tried on a phone.
- Merging always waits for an unlock.

## Order of work
1. Remove the wait screen; keep the look and the notice. 2. Seal the upload on locking. 3. Write it afterwards. 4. Background fetch and merge from the copy.
