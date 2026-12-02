# TASK-0032: Readable names, automatic fingerprint prompt, saving the sync secret in a password manager

- Status: in-progress
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0016, ADR-0021, ADR-0028

## Goal
Three small requests from the user: account names on the list are bigger and bolder; the unlock screen asks for the fingerprint by itself (cancel leaves the password box); a password manager can save the sync secret, and the secret can be shown again for another device.

## Acceptance criteria
- [x] Account name on a row: `text-base font-semibold` in the normal text colour.
- [x] Unlock screen offers the fingerprint once each time it is on the screen and the app is visible, when it is on and the password is not due; cancelling shows no error; the button and password box stay (tests).
- [x] The sync secret sheet has a form of its own (name `mfa-provider sync secret`, `new-password`, "Save in my password manager"); sending it removes the form and uses the system-screen excuse (ADR-0028) (test).
- [x] "Show sync secret…" (device password first, hides after a minute) exists since TASK-0017 step 4d; its sheet now has the save form too.
- [ ] The user tries all three on the phone.

## Decisions & notes (append-only, dated)
- 2026-12-02: The save form was promised by ADR-0021 but had not been built. Whether Google Password Manager offers to save it is unconfirmed; the form is removed after sending because managers decide to ask when a form is submitted or disappears.
- 2026-12-02: The automatic prompt is not offered while the app is out of sight, and is offered again each time the app comes back.

## Progress log (append-only, dated)
- 2026-12-02: Implemented with tests (UI 301). Not installed on the phone yet, because the user is testing the sync build.
- 2026-12-02 02:19: Installed on the phone over USB (over the existing app, vault untouched, not unlocked). Launched once with the phone locked: the page loaded, the plugins started (the unlock screen asked the keystore for the fingerprint by itself, as designed), no crash in the log; the process then exited cleanly because the phone was locked. Nothing about folders, the menu or About has been tried by a person yet.

## Next step
Build and install the APK after the user's current sync test; the user tries the three changes.
