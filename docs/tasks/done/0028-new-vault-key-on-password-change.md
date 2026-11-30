# TASK-0028: A new vault key on every device password change

- Status: done
- Created: 2026-11-30
- Updated: 2026-11-30
- Related ADRs: ADR-0027 (also ADR-0011, ADR-0016)

## Goal
After a device password change, an old copy of the vault and its old password no longer open
newer copies. Done when a change makes a new vault key, encrypts the body under it, and
biometric unlock, which wraps the old key, is turned off with the user told so.

## Acceptance criteria
- [x] A change makes a new vault key; the old key does not open the new file
- [x] Entries, unsaved changes and sync keys survive the change
- [x] If writing fails, the old password and key still work, in the file and in the session
- [x] Biometric unlock is turned off, its wrap deleted, and settings says so
- [x] The vault format spec says what a change writes (the format itself is unchanged)

## Decisions & notes (append-only, dated)
- 2026-11-30: user: "yes, new vault key on password change" (ADR-0027 option 1).
- 2026-11-30: none of this protects what an already opened old copy holds (ADR-0027 context).

## Progress log (append-only, dated)
- 2026-11-30: task created.
- 2026-11-30: done, tests first. `change_password` builds a new vault from the data in memory;
  `OpenedVault::rewrap` is removed. The shell deletes the biometric wrap and returns
  `PasswordChangeView { biometric_turned_off }`; settings says so. Sync keys are part of the
  vault data, which is what gets encrypted again. Not tried in a real window or on the phone.

## Next step
None. The real-window check is with TASK-0027.
