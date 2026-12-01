# TASK-0029: A password manager's screen must not lock the app on a phone

- Status: done
- Created: 2026-12-01
- Updated: 2026-12-01
- Related ADRs: ADR-0028 (proposed), ADR-0017, ADR-0021

## Goal
On Android the user can fill in a stored device password in "Change device password" (and the other screens that ask for one) without the password manager's fingerprint screen locking the app.

## Acceptance criteria
- [x] Focusing a password box tells the shell to expect a system screen (test).
- [x] The file-picker excuse command is renamed `expect_system_screen` everywhere.
- [x] The user confirms on the phone that the change-password form can be filled by the manager.

## Decisions & notes (append-only, dated)
- 2026-12-01: Reuse the ADR-0017 excuse rather than a new mechanism (ADR-0028, proposed).
- 2026-12-01: The user also asked to use the app id as an https address instead of `tauri.localhost`. Not possible without patching Tauri: the host is built as `<scheme>.localhost` with the fixed scheme `tauri` (wry, `tauri` crates), the app id has underscores, which are not valid in host names, and a real domain would need its own hosting for Android's asset links. Answered in chat; no change made.

- 2026-12-01: First version failed on the user's phone. adb logcat showed two Google screens in a row (AUTH_AND_FILL, then PASSWORD_BREACH_CHECK); the first return ended the excuse. Fix: one follow-up departure within 5 s (ADR-0028 updated, tests added).

## Progress log (append-only, dated)
- 2026-12-01: Implemented the focus hook in `PasswordInput`, rename done, UI tests pass.
- 2026-12-01: The user confirmed the fix on the phone.

## Next step
None: done. The user confirmed on the phone that Google Password Manager fills the form without locking.
