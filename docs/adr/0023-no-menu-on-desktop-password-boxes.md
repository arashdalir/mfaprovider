# ADR-0023: Password boxes have an eye button and, on desktop, no context menu

- Status: proposed
- Date: 2026-11-30
- Related tasks: TASK-0025

## Context
ADR-0022 keeps the webview's menu, limited to editing, in every text box. (User, 2026-11-30.)
On desktop it should not appear on password boxes, and they should have the usual eye button.

## Options considered
1. **No menu on desktop password boxes.** Pasting needs the keyboard.
2. Our own menu with Paste and Show/Hide password, reading the clipboard through a Rust command.
   Tried: the user reported that right-click did not work. Found afterwards: the clipboard
   command was missing from Tauri's list of allowed commands, so Paste would have been refused;
   whether that explains the whole report was not checked. It would also have let the app's
   screens read the clipboard, and added a dependency under a licence not yet allowed. The user
   dropped it as unnecessary.
3. The webview's menu cut down to Paste plus an added item. More COM code, Windows only.

## Decision
Option 1. This replaces ADR-0022's "text boxes keep a menu" for password boxes on desktop only.
Every password box has an eye button on every platform. A box starts hidden and is hidden again
once emptied. The webview's own reveal button is turned off so that there is only one. On
Android, iOS and iPadOS (recognised by the user agent) long press keeps the system's menu. A box
that hides its content but is not for a password (the account's secret key) is marked
`data-keeps-menu` and keeps the menu.

## Consequences
+ A password box offers nothing by right-click, the menu key or Shift+F10, shown or hidden.
- Pasting a password on desktop needs the keyboard (Ctrl+V, Cmd+V) or a password manager that
  fills the box itself.
- An iPad that reports a desktop user agent would lose the menu there too.
