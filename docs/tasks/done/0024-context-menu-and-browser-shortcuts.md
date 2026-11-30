# TASK-0024: The app's own context menu; no browser menu or shortcuts

- Status: done
- Created: 2026-11-27
- Updated: 2026-11-30
- Related ADRs: ADR-0022

## Goal
(User, 2026-11-27, with a screenshot.) On Windows a right-click shows the web browser's menu (Back, Refresh, Save as, Print, Inspect). It must go, and so must the browser's shortcuts. A right-click on an account should offer the app's own actions (the user named show/hide, copy, delete, show secret key). Then install on the user's phone.

## Acceptance criteria
- [x] No browser menu anywhere except in text boxes (paste must stay)
- [x] An account's menu: copy code, show/hide code, next code, edit, show secret key, delete; delete and show secret key keep their confirmation and password
- [x] Browser shortcuts off on Windows; copy and paste keep working; checked in the running app
- [x] Installed on the phone

## Decisions & notes (append-only, dated)
- 2026-11-27: Tauri 2.12.5 exposes neither of WebView2's two settings. Plan: block the menu in the UI (the native "no menus" setting would also take paste from text boxes) and turn the shortcuts off with WebView2's `AreBrowserAcceleratorKeysEnabled`.

## Progress log (append-only, dated)
- 2026-11-27: Task created.
- 2026-11-27: Built, UI tests 229, backend 147, `cargo deny` ok. Checked in a real WebView2 window (an isolated copy with its own app id, empty vault and test data): the browser menu is blocked on a heading and allowed in the search box; the account menu shows; Delete asks first with Keep focused; Show secret key asks for the device password and shows nothing before it. **Shortcuts not checked:** Windows would not bring the test window to the front, so no keys were sent. Selected menu items beyond these and long press were not tried in a real window.
- 2026-11-27: Found on the way: port 5173 was serving another project, and the first test copy loaded it. `vite.config.ts` now has `strictPort` (the user’s own session uses `tauri.alt-port.conf.json`, port 5174, which overrides the port).
- 2026-11-27: CI passed on `5c11985`.
- 2026-11-27: Installed on the Pixel 10a over Wi-Fi (the PC had to be paired again) as an update: the first-install time is unchanged. The app was started. Nothing was tried on the screen.
- 2026-11-27: User report (screenshot, Windows): the text-box menu on the password field has the webview's "Import passwords" item; a window at `edge://settings/autofill/passwords` showing a load error is beside it (presumably opened by that item). Proposed, awaiting the user: keep only the editing items in that menu.
- 2026-11-30: User: remove "Import passwords"; no "Generate password" button. Menu and shortcuts are fine (Windows), long press on an account works on the phone. Plan: on Windows keep only an allowed list of editing items in the text-box menu, confirm the item names in a real window, then add this to ADR-0022 and mark it accepted.
- 2026-11-30: Done: `text_menu.rs` (3 tests, shell 150, fmt and clippy ok). Checked in an isolated real window on the empty setup screen's password box: "Import passwords" is reported as `other` and is removed; left are emoji, undo, redo, cut, copy, paste, paste as plain text, select all, with separators between groups (read from the menu collection after filtering, by temporary logging since removed). No item was clicked. Criteria 2 and 3 rest on the user's report that menu and shortcuts are fine, and long press on the phone. ADR-0022 updated and accepted. The change is Windows only; no phone install needed.
- 2026-11-30: CI passed on `7300814`. Task closed.

## Next step
None.
