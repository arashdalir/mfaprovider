# TASK-0045: Themed (monochrome) launcher icon on Android

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: none

## Goal
With themed icons on, the phone draws our ring and keyhole in the theme's colours.

## Acceptance criteria
- [x] Monochrome layer in the adaptive icon, inside the 66 dp safe zone; the build contains it.
- [ ] Seen by the user on the phone with themed icons on.

## Decisions & notes (append-only, dated)
- 2026-12-03: `pnpm tauri icon` rewrites `mipmap-anydpi-v26/ic_launcher.xml` and would drop the `<monochrome>` line; put it back after regenerating icons.

## Progress log (append-only, dated)
- 2026-12-03: Task created.
- 2026-12-03: `drawable/ic_launcher_monochrome.xml` added and referenced; debug APK built with it. Installed on the phone at the user's request; look unchecked.

## Next step
Install on the phone when the user says; user checks the look.

- 2026-12-03: User's screenshot of the app search shows the default Tauri logo on white, also after uninstall and reinstall. Every icon image in the installed build (identical by hash to the local APK) is the new one, so the launcher's saved icon is suspected, not yet proven.
