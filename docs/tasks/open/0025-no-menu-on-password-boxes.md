# TASK-0025: Password boxes: eye button, no context menu on desktop

- Status: in-progress
- Created: 2026-11-30
- Updated: 2026-11-30
- Related ADRs: ADR-0022, ADR-0023

## Goal
Every password box has an eye button, and on a desktop right-clicking one shows no menu (user's
requests, 2026-11-30). Done when that holds in the app and the decision is recorded.

## Acceptance criteria
- [ ] Eye button shows and hides; the box starts hidden and is hidden again once emptied
- [ ] No menu on desktop password boxes, shown or hidden
- [ ] Only one eye (the webview's own is off)
- [ ] Other text boxes and the account's secret key box keep their menu; phones keep long press
- [ ] Checked in a real window
- [ ] ADR-0023 reviewed by the user

## Decisions & notes (append-only, dated)
- 2026-11-30: "the password page" is read as every password box, not only the unlock screen.
- 2026-11-30: first request was no menu; then Paste and show/hide in our own menu plus an eye.
- 2026-11-30: user: right-click did not work; let it be, it is not necessary. Menu, clipboard
  command, `arboard` and the licence exception removed. Eye kept.

## Progress log (append-only, dated)
- 2026-11-30: task created. "No menu" implemented, tests pass, not committed.
- 2026-11-30: eye button, menu and clipboard command added; automated checks passed.
- 2026-11-30: menu and clipboard parts removed; UI 238, shell 150, typecheck and clippy pass.

## Next step
User confirms in the real window (eye works, only one eye, no right-click menu) and reviews
ADR-0023; then move this task to `done/`.
