# ADR-0028: A password manager's screen on a phone does not lock the vault

- Status: proposed
- Date: 2026-12-01
- Related tasks: TASK-0029
- Refines: ADR-0017 (same excuse, a second reason to use it), ADR-0003

## Context
(User report, 2026-12-01.) On Android, tapping a password box brings up the password manager. To fill in a saved password it asks for fingerprint or face, and that screen takes the app off the display. ADR-0003 locks the vault when that happens, so the user lands on the unlock screen and cannot finish "Change device password" with a stored password. ADR-0021 listed this as not yet tried.

## Options considered
1. **Keep locking.** Safe, but a stored password cannot be used for any screen that asks for one while unlocked (change password, show sync secret, turn sync off).
2. **Excuse one departure, as in ADR-0017, announced when a password box gets focus.** The excuse already exists, is enforced in the shell, ends when the app is back, and expires after 2 minutes.
3. **Switch background locking off while a password screen is open.** Far wider than needed.
4. **Detect the manager's screen from the shell.** Android does not tell an app which screen covered it.

## Decision
Option 2, plus one follow-up trip. The first version (one trip only) did not work on a Pixel 10a: the phone's log showed Google Password Manager opening its fill dialog (`AUTH_AND_FILL`) and, two seconds after the fingerprint was accepted, a second transparent screen (`PASSWORD_BREACH_CHECK`). The first trip was excused and the app came back to the screen, which ended the excuse, so the second trip locked.

So after an excused trip ends, **one more departure within 5 seconds** is excused; after that one the excuse is gone. This applies to the file picker as well. The excuse command is renamed from `expect_file_picker` to `expect_system_screen`, because it now has two reasons. The UI calls it when a password box gets focus. The other rules of ADR-0017 stay: only on mobile, only while unlocked, only `Backgrounded` (never `Suspended`), 2 minutes at most, cleared on return.

## Consequences
- For up to 2 minutes after a password box is focused, leaving the app (for example to the home screen) does not lock it. The vault was open anyway; the screens with password boxes are shown only while it is unlocked. `FLAG_SECURE` still hides the content from the recent-apps view.
- The unlock and create screens also focus a password box, but the excuse is only granted while unlocked, so nothing changes there.
- Focusing a password box and then leaving the phone unattended is covered for 2 minutes; the idle lock is unchanged and still applies.
- A second, unrelated departure within 5 seconds of returning from the excused one is also not locked. Further ones lock.
- **Not yet tried on the phone with the follow-up.** Whether the manager's screen is reported as `Backgrounded` and not something else has to be checked with the user's password manager.
