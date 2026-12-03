# ADR-0037: Look for changes in the sync sources before the codes are shown

- Status: accepted; its wait screen is replaced by ADR-0038
- Date: 2026-12-03 (amended the same day after the user's answers: wait screen reopening, a merge result page)
- Related tasks: TASK-0034
- Related ADRs: ADR-0018 (merge rules), ADR-0032, ADR-0034, ADR-0036

## Context
(User, 2026-12-03.) If a device does not sync before it is used, someone may look for a code that another device added, or reorganise folders, before the other device's changes have been merged. Two sets of changes made apart are then merged by the rules of ADR-0018, and one of them can be lost.

What the merge does today, per id: the record with the newest `updated_at` wins as a whole; a deletion wins a tie; an edit newer than a deletion brings the record back; counters keep the higher value; the order of the list is per device. So:

| Both devices changed… | Result today |
|---|---|
| different accounts | both kept |
| the same account, different fields (issuer on one, notes on the other) | the newer whole record wins; the other edit is lost, silently |
| an account on one, deleted on the other | the later of the two wins |
| a folder's name or colour on both | the newer wins |
| an account moved into a folder here, deleted there | the later wins; a folder deleted elsewhere leaves its accounts loose |
| a folder moved to another sync target here, accounts edited there on the old target | those edits are ignored here (the account lives in the new target) and the other device loses the folder until it joins the new target |
| the same account added on both, with different ids | two accounts (no dedupe) |
| a device with a wrong clock | its edits win or lose wrongly (known limit) |

Everything above is only a problem when two devices change things *before seeing each other's changes*. Syncing before locking (ADR-0036) and looking before use (this ADR) shrink that window; they do not remove it, since a device can be offline.

## Options considered
1. **Show the codes at once and sync in the background** (today). Fast; the window for conflicts is the whole time until the first round, and the round brings new accounts in after the person has looked.
2. **Wait for every round before showing anything.** Removes the window, but an offline phone, or a slow cloud app, keeps someone from a code they need now. Rejected.
3. **Look first, wait only when something is there** (the user's proposal). At unlock, check each sync source quickly; if a source has changes this device has not merged, merge them before the list is shown, with a way out.
4. **Make the merge itself better** (field by field, or keep both copies of a clash). More work and a format change; useful on its own, and does not replace looking first.

## Decision (proposed)
Option 3, and a small start on 4:

**Looking.** Right after unlocking, for every sync target, read its file with a short limit (8 seconds) and compare its revision with the highest this device has merged. A newer revision means another device wrote. Nothing is merged or written during the look. (A new core call: it opens the file's header with the target's keys and reports the revision.)

**The wait screen.** It appears only while the look or a needed merge is under way, and lists the sources by name with their state: *checking*, *up to date*, *changes found, syncing*, *synced*, *could not be reached*. When every source is up to date or unreachable, the list is shown at once (the wait screen flickers by at most the look's time and, with nothing found, is skipped). When changes were found, the list is shown when their merges are done.

**Leaving the wait screen early.**
- Before any source has reported changes, **Show my codes** needs no question: nothing is known to be waiting.
- After changes were found and a merge has not finished, the same button asks first: "Another device changed things. If you change something here before this finishes, one of the changes can be replaced by the newer one. Continue anyway?" On yes, the list is shown and the merge goes on in the background (it is the ordinary automatic round).
- A source that failed needs no question; the wait screen is left as soon as no source is still syncing.
- A cap of 30 seconds in all: after that the button is offered without delay, still with the question if something was found and is not done.
- **If the screen was left before the look had finished** and it then finds changes, or a merge that was started finishes with something to decide, the list shows a notice at its top: "Changes from another device arrived while you were working. See what changed." (and the sync icon turns to a warning, ADR-0034's icon rules). The wait screen is not forced back in front of the person, so a form they are filling in is not lost; the notice stays until the merge result has been opened.

**Not changing the unlock.** The vault is unlocked first, as today; the wait screen shows no secrets. Biometric unlock behaves the same.

**Merge: the rules stay automatic, a result page follows them.** The merge keeps its per-record rule (ADR-0018) and stays automatic and the same on every device. Nothing waits for an answer. After a round the device lists what the merge **displaced or dropped** on this device, and the person can then make follow-up edits (which are ordinary changes and sync like any other). A "merge result" page, opened from the notice or the Sync screen, lists, with the target each belongs to:
- **Deleted elsewhere** (an account or folder of this device was deleted by another device after this device last changed it): the account is gone here, the page keeps its details until decided. Actions: *Accept the deletion*, *Reinstate* (the account comes back and wins everywhere), *Keep on this device only*, *Move to another sync* (a copy under a new id in the chosen target; the old id stays deleted).
- **Changed on both** (same account, this device had edited it since its last good sync and another device's newer version won): both versions side by side with their modification times, never the secret itself (whether the secrets are equal, and the current code of each, hidden unless the person shows codes). The other device's version stays, as the merge decided. Actions for this device's version: *Use this one* (re-stamped so it wins everywhere), *Keep both* (a copy under a new id), *Drop it*.
- **The same account twice** (different ids, equal type, secret and parameters, in one sync target): not kept twice; one is kept by a fixed rule every device applies the same way (the older creation time, then the smaller id) and the other is deleted. If they sat in different folders, the page asks which folder is right; until answered the kept one stays in the folder it has. An account that is in **different sync targets** is never merged (it may be kept there on purpose).
- **Looks the same, secret differs** (same issuer and account name, other secret: probably a re-enrolled account): never merged or dropped by the program; shown as *Changed on both* so the person decides.
- **Arrived without conflict** (added or changed by other devices): a count and a collapsed list, not questions. A first join shows what it already shows (ADR-0018 preview), not a page of questions.

Rules for this page:
- **The merge never waits for it.** If nothing is answered the outcome is exactly today's. The page only offers corrections. This keeps every device converging to the same data.
- **What it keeps is secret.** A displaced version holds a secret, so it is kept only inside the encrypted vault, in this device's own part (never in a sync file), and is removed when decided, when the account it is about is deleted for good, or after 30 days, whichever is first.
- **How it knows what changed here:** the device keeps, per sync target, the time of its last good round (a field in the local payload; no format version change); a record with a modification time after that was changed here since. A clock that is off, or a crash before the time was saved, can give a question that was not needed, never lose data.
- **Answers are ordinary edits** (a re-stamp, a new id, a deletion with a marker) and are made by the existing operations, so they sync and can themselves be displaced by a newer change elsewhere.

**Not now:** field by field merging (it would need per-field times in the sync file: a new sync format), and resolving conflicts while the vault is locked.

## Consequences
+ A device that was used elsewhere shows the new accounts before anyone looks for one, in the usual case, and the conflict window shrinks to "both devices used offline" and "someone chose not to wait".
+ Nobody is kept from their codes: an unreachable source never blocks, and a person can always continue.
- Unlocking can take up to the look's limit longer when a source is slow, with a screen explaining why.
- Reading each file at every unlock is more file access (the interval round already does so every few minutes).
- A new core call for the look, a persisted last-good time per target, a list of displaced versions in the local payload, a wait screen and a merge result page, tests with fake providers and for the same outcome on every device.
- Phases, each leaving the tree green: (1) the look and the wait screen; (2) the last-good time and detection of displaced versions, with a notice; (3) the result page and its actions; (4) dropping the exact duplicates.
- A displaced edit can be recovered by the person (within 30 days) instead of being lost; but the other device's version still wins until they choose.
- Deleted records are forgotten by every device after the tombstone retention period; a device that was away longer brings them back as new arrivals (a known limit, now visible on the page).
