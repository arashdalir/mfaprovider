# ADR-0022: No browser menu or browser shortcuts; accounts have their own menu

- Status: accepted (user, 2026-11-30)
- Date: 2026-11-27
- Related tasks: TASK-0024

## Context
(User, 2026-11-27.) The app's screens are drawn by a webview, which brings a web browser's right-click menu (reload, save as, print, inspect) and shortcuts. In an authenticator, printing or saving the page can copy what is on screen out of the app. Tauri 2.12.5 offers neither of WebView2's settings for this.

## Options considered
1. WebView2's "no context menus" setting. It also removes the menu from text boxes, and with it pasting by mouse. Windows only.
2. **The UI cancels the menu event everywhere but in text boxes.** Works on every platform and can be tested.
3. Shortcuts: cancel their key events in the UI. Needs a list that has to be complete.
4. **Shortcuts: WebView2's `AreBrowserAcceleratorKeysEnabled = false`**, which Microsoft documents as turning off the browser's keys while keeping text editing keys.
5. Text boxes on Windows: keep the webview's whole menu. It offers "Import passwords" (user's report, 2026-11-30), which leads toward the browser engine's password store.
6. **Text boxes on Windows: remove every item but an allowed list of editing items**, through WebView2's `ContextMenuRequested` event.
7. Text boxes: our own menu. Pasting from it would need the page to read the clipboard.

## Decision
Options 2, 4 and 6. In text boxes only Emoji, Undo, Redo, Cut, Copy, Paste, Paste as plain text and Select all remain; items added by later webview versions stay out, and a menu that cannot be filtered is not shown. Accounts get the app's own menu (right-click, or long press on touch screens) from the UI library already in use: copy code, show or hide code, next code, edit, show secret key, delete. "Show secret key" and "Delete" open the editor at that step, so the device password and the confirmation are asked as before; the menu itself deletes and reveals nothing.

Reaching these needs small `unsafe` blocks around COM calls and, on Windows, direct use of `webview2-com` and `windows-core`, in the versions Tauri already brings.

Also: the development server must get exactly the port the window opens (`strictPort`). Otherwise a debug build shows whatever else serves that port and gives it the app's commands.

## Consequences
+ One menu for mouse and touch; printing and saving are not offered.
- Outside text boxes, selected text can be copied only with the keyboard.
- With Inspect gone from the menu and the browser keys off, neither offers developer tools in a Windows debug build.
- Other platforms' text-box menus are not filtered.
- The `unsafe` blocks and the two crates must follow Tauri's WebView2 version.
- Nothing equivalent was needed or checked for Linux and macOS webviews' shortcuts.
