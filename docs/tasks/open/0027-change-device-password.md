# TASK-0027: Change the device password in settings

- Status: in-progress
- Created: 2026-11-30
- Updated: 2026-11-30
- Related ADRs: ADR-0011, ADR-0016, ADR-0024

## Goal
(User, 2026-11-30.) A setting to set a new device password. Done when settings offers it and the
rules for new passwords apply.

## Acceptance criteria
- [x] Current password, new password twice, strength meter; at least 8 characters and "Fair"
- [x] A wrong current password changes nothing
- [x] ~~Biometric unlock stays on~~ replaced by TASK-0028: it is turned off (ADR-0027)
- [x] The screen says a forgotten password cannot be reset
- [ ] Tried in a real window

## Decisions & notes (append-only, dated)
- 2026-11-30: "reset" is read as changing it: the current password is required (the core already
  does this). There is no way back from a forgotten password.
- 2026-11-30: only the key slot is rewrapped (ADR-0011); the vault key stays. Someone who has an
  old copy of the vault and its old password can therefore still get the key, which also opens
  later copies. For TASK-0013 (security review): whether a change should offer a new vault key.
- 2026-11-30: decided before that: every change makes a new vault key (ADR-0027, TASK-0028).

## Progress log (append-only, dated)
- 2026-11-30: task created.
- 2026-11-30: done, tests first. Shell 152, UI 261, typecheck, build, clippy, fmt. Not tried in a
  real window, not built for Android.

## Next step
User tries it in the app; then move this task to `done/`.
