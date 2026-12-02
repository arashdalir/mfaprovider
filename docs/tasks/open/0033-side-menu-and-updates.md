# TASK-0033: A side menu, an About page with the project link, and app updates from GitHub

- Status: open
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0031 (to be written), ADR-0030

## Goal
A side menu that gathers the app's features (accounts, import, sync, settings, about, lock), an About page with the version and a link to the project on GitHub, and a way to find and install a newer version, so that devices that refuse a newer file format can be brought up to date.

## Acceptance criteria
- [x] Side menu (a panel from the side) with Import, Sync, Settings and About; Lock stays at the top end; the list stays the first screen. Closes with Escape, the back button and a tap outside.
- [x] About: version, licence (AGPL-3.0-or-later), link to the project on GitHub, opened by the system through `tauri-plugin-opener` for one fixed address (ADR-0033, proposed).
- [ ] Update check (ADR-0031): the user can ask whether a newer version exists; the source repository is a setting (default: this project) for forks.
- [ ] Installing an update only from a release whose signature verifies against a key built into the app (ADR-0031).
- [ ] A device that refuses a newer vault or sync file shows "update the app" and, when the update feature exists, a way to start it.

## Decisions & notes (append-only, dated)
- 2026-12-02: Requested by the user: let older apps refuse a newer file until they update; update from the GitHub repository, with the repository configurable for forks; a side menu with a link to the project.
- 2026-12-02: Facts to design with: the app makes no network calls today (the page's content security policy allows none; the Android INTERNET permission is there but unused). Android cannot install silently: the system installer asks the user, and it accepts an update only if the new APK is signed with the same key as the installed app, so a fork's build can never update this app (it fails safely). Tauri has a signed-updater for computers (the signature is checked against a public key built into the app). A self-updater is a supply-chain risk; it needs signed releases.
- 2026-12-02: The Lock button stays at the top end of the app, outside the side menu (user).
- 2026-12-02: Open for the user: where the release signing keys live. Proposal in chat: private keys offline on the maintainer's machine, never in CI; signing by a local script; public key built into the app; key rotation planned in from the start (Android signature scheme v3 lineage; the app may carry more than one public key). A lost Android key means users cannot update without uninstalling (which deletes the vault), so a backup of it is essential.
- 2026-12-02: The user will create the signing key offline, with a password-protected online backup. The maintainer signs on their own machine with a script we provide; the key is never handed over and never in CI. The user asked about using the private key of their website (area-51.dev): advised against (see ADR-0031 when written): a dedicated key per purpose; the domain may host the release manifest and prove ownership, but must not be the signing key.

## Progress log (append-only, dated)
- 2026-12-02: Task written. No code yet.
- 2026-12-02: Menu and About built and tested (UI 326). `tauri-plugin-opener` raised three unmaintained notices (zbus family, Linux only); recorded as reasoned exceptions in `deny.toml` (both manifests pass `cargo deny`). Not tried on a device.
- 2026-12-02 02:19: Installed on the phone over USB (over the existing app, vault untouched, not unlocked). Launched once with the phone locked: the page loaded, the plugins started (the unlock screen asked the keystore for the fingerprint by itself, as designed), no crash in the log; the process then exited cleanly because the phone was locked. Nothing about folders, the menu or About has been tried by a person yet.

## Next step
Update check and signing: write ADR-0031 (updates) and the signing script for review, after the user has tried the menu.
