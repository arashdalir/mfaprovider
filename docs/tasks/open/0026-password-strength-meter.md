# TASK-0026: Password strength meter

- Status: in-progress
- Created: 2026-11-30
- Updated: 2026-11-30
- Related ADRs: ADR-0024

## Goal
Wherever a new password is set, show how hard it is to guess (user's request, 2026-11-30). Done
when the create-vault screen shows it and the sync setup (TASK-0017 step 4) can use it.

## Acceptance criteria
- [x] Strength is estimated in the core, with tests
- [x] A meter on the create-vault screen, readable without relying on colour (in tests; not seen in a real window)
- [x] The estimate is never logged or stored; the password goes nowhere new outside the app
- [ ] ADR-0024 reviewed by the user
- [x] Noted in TASK-0017 for the sync password

## Decisions & notes (append-only, dated)
- 2026-11-30: today only the create-vault screen sets a new password; changing the device
  password has no screen yet.

## Progress log (append-only, dated)
- 2026-11-30: task created.
- 2026-11-30: core, command and meter done, tests first for core and meter. UI 251, shell 151,
  core strength tests 6, typecheck, build, clippy, fmt and both `cargo deny` runs pass. Not
  checked in a real window, not built for Android.

## Next step
User reviews ADR-0024. See the meter in a real window with the sync setup screen (or a clearly
labelled test copy, warning the user first), then move this task to `done/`.
