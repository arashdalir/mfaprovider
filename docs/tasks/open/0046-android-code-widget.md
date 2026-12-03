# TASK-0046: Android home screen widget for chosen codes

- Status: open (after the current debugging)
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: to be written first (widget and its unlock)

## Goal
The user puts chosen accounts on the home screen. Tapping one asks for the password or biometrics, then shows that code and lets them copy it.

## Acceptance criteria
- [ ] ADR accepted: what the widget stores and shows, how the tap unlocks, what locks again.
- [ ] A widget can be added for a chosen account; it never shows a code or secret on the home screen.
- [ ] Tap, verify, see and copy the code; tried by the user.

## Decisions & notes (append-only, dated)
- 2026-12-03: Idea from the user. To settle in the ADR: whether the widget may show the account's name (visible to anyone looking at the phone), and that no secret may be kept outside the encrypted vault.

## Progress log (append-only, dated)
- 2026-12-03: Task created; nothing designed or built.

## Next step
After the current debugging: write the ADR and discuss it with the user.
