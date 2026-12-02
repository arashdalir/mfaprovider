# TASK-0035: Drag an account into a folder, and four more folder icons

- Status: in-progress
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0030 (folders)

## Goal
The user can drag an account card onto a folder card to put it in that folder, and drag it onto the open folder's header to take it out. Folders can also have a red cross, a medicine, a web and a remote-server icon.

## Acceptance criteria
- [x] Icons `redcross`, `medicine`, `web`, `server` in the folder icon set (names are stored in the vault, so they never change).
- [x] A grip on each account card starts a drag with mouse or finger (pointer events, so it also works on the phone, where the HTML drag API is unreliable).
- [x] Dropping on a folder card moves the account there; dropping on the open folder's header moves it out; dropping elsewhere does nothing.
- [x] The folder under the pointer is highlighted; a label follows the pointer.
- [x] Not offered while searching (results are mixed).
- [x] Tests for the drop-target lookup and for the move.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user, together with "lock after a few minutes of inactivity". That lock already exists (Settings, "Lock automatically after": 1, 5, 15, 30 minutes or never; default 5), so nothing to build; the user is told where it is.
- 2026-12-02: Drag starts from a grip, not from the whole card, so scrolling the list and the card's context menu keep working. The editor's Folder choice stays as the keyboard route.

## Progress log (append-only, dated)
- 2026-12-02: Task written.
- 2026-12-02: Done and tested (UI 341 tests, typecheck, lint, build ok): four icons; `drag.ts` (pointer-event drag from a grip, drop-target lookup); folder cards and the open folder header are drop targets; no grip while searching. Not tried on a device. Known limit: no auto-scroll while dragging, so a folder scrolled out of view cannot be reached (use the account editor then).

## Next step
Try it on the PC and the phone; add edge auto-scroll if the list is long enough to need it.
