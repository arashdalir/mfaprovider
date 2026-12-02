# ADR-0033: Opening the project's link with the official opener plugin

- Status: proposed
- Date: 2026-12-02
- Related tasks: TASK-0033

## Context
(User request, 2026-12-02.) The About page links to the project on GitHub. Inside the app's web view a link would load the page in the app itself, which must never show anything but the app (the content security policy allows nothing else). The system's browser has to open it, and on Windows, Android and Linux that takes platform code.

## Options considered
1. **`tauri-plugin-opener`**, the official plugin: one call, maintained with Tauri, handles each platform.
2. **Our own platform code** (an Android intent in a Kotlin plugin, the Windows shell call, `xdg-open`). No new dependency, but more code to get right and keep working on each system.
3. **Show the address as text with a "Copy link" button.** No dependency and no browser launch, but less friendly.

## Decision
Option 1, used only from the Rust side: the command `open_project_page` opens one fixed address (a constant in the shell). **The page never supplies an address**, so it cannot make the app open anything else. The plugin's own commands are not enabled for the page (no `opener` permission in the capability file).

## Consequences
+ Works on every platform with little code.
- A new dependency. On Linux it brings `zbus`, `zvariant` and friends, which `cargo deny` reports as unmaintained (RUSTSEC-2026-0370, -0371, -0372). They are notices about maintenance, not vulnerabilities, they are compiled for Linux only, and they are recorded as reasoned exceptions in `deny.toml` beside the existing gtk one. Revisit when `zbus` moves on or Tauri's plugin changes.
- Opening a link leaves the app, which on a phone is a system screen. It happens only when the user presses the link on the About page, with the vault unlocked; the excuse of ADR-0017 and ADR-0028 is used so that it does not lock the app.
