# TASK-0036: Move accounts out of a folder, select several, and try two-column cards

- Status: in-progress (waiting for the user to try it)
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0030 (folders)

## Goal
Moving accounts between folders does not need dragging. An account's menu has "Move out of folder" and "Select". In selection mode every card has a checkbox and a bar on top moves all selected accounts into a folder or to "no folder". After that, the card layout is tried with two half-width cards side by side.

## Acceptance criteria
- [x] Account menu: "Move out of folder" (only for an account that is in a folder that exists) and "Select".
- [x] Selection mode: a checkbox on each card (no drag grip), a top bar with the count, "Select all shown", a "Move selected to" choice (No folder, or any folder) and Cancel.
- [x] Selecting works inside a folder, on the main list and in search results.
- [x] Moving applies to every selected account, then ends selection; on an error the selection stays and the error is shown.
- [x] Tests for each of these.
- [x] Experiment: two cards per row (half width), easy to switch back; the user decides whether to keep it.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user after trying drag and drop: "a way to move items out of the folder", "an option on the item", "multiple selection and options on top", then "as a test, after the other requests are finished", smaller rectangular cards, two per row.
- 2026-12-02: Moving several accounts makes one vault save per account (existing `put_entry_in_folder` command). Fine for tens of accounts; a bulk command is the next step if it feels slow.

## Progress log (append-only, dated)
- 2026-12-02: Task written.
- 2026-12-02: Done and tested (UI 349 tests, typecheck, lint, build ok): menu items "Move out of folder" and "Select"; selection bar (count, select all shown, move to folder or no folder, cancel); one vault save per moved account. Two-column try-out is a setting ("Show cards two to a row (try-out)", off by default): a half-width card has the code on its own line, an icon-only show/hide, and no order arrows (drag, select or the editor move accounts instead). Not tried on a device; the phone width is the real test of whether the code fits.

- 2026-12-02: The user liked the two-column cards but wanted folders and accounts the same size: both now use `COMPACT_CARD_CLASS` (min height, same padding); a compact folder card has name on top and the count on its own line; the grid stretches cards in a row to match. UI 351 tests green. Not seen on a device.

## Next step
The user tries both on the PC and phone and decides whether two columns stays; if it stays, make it the default and decide what happens to the order arrows.
