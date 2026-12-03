# TASK-0039: Card layout on the phone, reorder by the move handle

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: none (no decision beyond TASK-0036)

## Goal
Account and folder cards look right on a phone in both layouts, and the move handle also reorders, so the up/down arrows go.

## Acceptance criteria
- [x] Full-width card: no arrows next to the countdown; the edit button sits on the title's line.
- [x] Two-column card: the move handle (or selection checkbox) is on the second line with the code, so the name has the whole first line.
- [x] Dragging the handle onto another account moves the dragged account to that place; onto a folder it still moves it into the folder.
- [x] Tests updated; typecheck, lint, vitest green.
- [x] One card shape on every screen: the two-line layout (badge, title, edit; then handle and code) in one column and in two; folder cards the same.
- [x] The page scrolls while a handle is held near the top or bottom edge.
- [ ] Looked at by the user on the phone and the PC. (PC: yes, 2026-12-03, "looks really well"; phone: not yet.)

## Decisions & notes (append-only, dated)
- 2026-12-03: Requested by the user after trying the phone build: arrows clash with the timer in the full card, the edit button sits below the title, names are cut short in the two-column card.

## Progress log (append-only, dated)
- 2026-12-03: Done in code. Full card: arrows removed, edit button inside the title row. Compact card: badge, title and edit on line one; handle (or checkbox) and code on line two. `drag.ts`: `DropTarget` is a folder or an account (`DROP_ENTRY_ATTRIBUTE`); `useEntryDrag(onDrop, onReorder)`; dropping on another account calls `moveEntry` with that account's position; the card under the pointer gets a ring. Handle label is now "Move <title>: drag into a folder or onto another account". UI tests 371 green, typecheck, lint, build clean. Not looked at on a real phone; the layout is unchecked visually.
- 2026-12-03: Unified: `CARD_CLASS` is the one shape (`COMPACT_CARD_CLASS` removed); `compact`/two-column now only makes the code smaller. `FolderCard` always puts the count on the second line. Scrolling: `edgeScrollStep` and an animation-frame loop in `useEntryDrag` scroll the window within 80 px of an edge (up to 18 px a frame) and recompute the drop target as the page moves. UI tests 375, typecheck, lint, build clean. Not seen in a real window.

## Next step
User to look at it on the phone. Then move this task to done/.
