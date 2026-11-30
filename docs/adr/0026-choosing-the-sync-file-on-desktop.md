# ADR-0026: Choosing the sync file on desktop

- Status: accepted (user, 2026-11-30)
- Date: 2026-11-30
- Related tasks: TASK-0017

## Context
Turning sync on, joining and moving need the user to say where the sync file is. The app has no
file dialog: files for import are read by the page's own file input, which gives the content and
no lasting path. The app writes to the sync file, so whoever chooses the path decides what gets
written (ADR-0020).

## Options considered
1. The user types the path. No dependency; error-prone, and the page supplies the path.
2. A dialog opened by the page (Tauri's dialog plugin with its JavaScript permissions). The page
   receives the path and sends it back, so faulty code in the page could name any path.
3. **A dialog opened by the Rust side** (the same plugin or the library under it, `rfd`; the page
   gets no dialog permission). Rust keeps the chosen path; the page only asks for the dialog and
   shows the path.

## Decision
Option 3. The sync commands take no path from the page: they use the one chosen in the
last dialog, or the one stored in the vault. Which of the two libraries is decided by what they
add and their licences. Android is separate (step 5 of TASK-0017).

## Consequences
+ The page cannot make the app write to a path the user did not pick.
- One more dependency on desktop.
- The dialog itself cannot be covered by automated tests; it stays a thin wrapper.
