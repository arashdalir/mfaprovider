# TASK-0034: Automatic sync (TASK-0017 step 4e, part)

- Status: open
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0032 (proposed)

## Goal
While the vault is unlocked and sync is on, rounds run by themselves after a change, on unlock and return to the app, and every few minutes; failures are quiet and visible on the Sync screen; the setting is per device.

## Acceptance criteria
- [x] ADR-0032 accepted by the user (with the icon rule).
- [ ] Core/shell: a round that reads and writes without holding the service (read, merge, conditional write, retry), with tests.
- [ ] Triggers: debounce after a change, unlock/foreground, interval; one round at a time; back-off after failure (tests with a fake clock).
- [ ] A top-bar icon while sync is on and either automatic sync is off or changes are not yet synced; it opens the Sync screen with the reason (tests).
- [ ] Setting "Sync automatically" and the interval, per device.
- [ ] Sync screen: last good time, last problem, warnings kept until seen; Sync now unchanged.
- [ ] `docs/sync.md` updated: "Sync does not run by itself yet" replaced by what is true.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user. The earlier note stays: the service mutex is held during file access today; this task must fix that first.
- 2026-12-02: Found while testing: the PC dialog only listed `.mfasync` files, but OneDrive on a phone kept `.txt`; joining now shows all files (done, no ADR needed).
- 2026-12-02: ADR-0032 accepted by the user with one change: an icon on every device shows when automatic sync is off or a change is not yet synced.

## Progress log (append-only, dated)
- 2026-12-02: Task and ADR-0032 (proposed) written. No code yet.

## Next step
The non-blocking round (after the folder work, TASK-0031).
