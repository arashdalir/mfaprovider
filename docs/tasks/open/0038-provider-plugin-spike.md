# TASK-0038: Spike: can storage providers be WebAssembly plugins?

- Status: in-progress
- Created: 2026-12-02
- Updated: 2026-12-02
- Related ADRs: ADR-0035 (proposed), ADR-0034, ADR-0018

## Goal
Answer, with measurements, the questions that decide ADR-0035, before any real design work. The spike code is throwaway and lives outside the app (or on a branch); only the findings are kept.

## Acceptance criteria
- [x] A tiny plugin (Rust to wasm32) doing a conditional replace through a host-provided web-request ability runs in a host program on the PC (read and create not written: same mechanism).
- [x] The same host code builds for Android (aarch64); size cost measured (about 1.1 MB on Windows, about 1.3 MB on Android, as stripped size-optimised binaries). Not run on a phone.
- [x] The plugin can express a conditional replace (If-Match style) through the host ability: right version 200, stale version 412.
- [x] The host adds credentials; the plugin never sees them: the fake service received the token, a scan of the plugin's whole memory did not contain it.
- [x] Findings on sign-in, from documents only (nothing tried with a real account): Microsoft's device-code flow exists for public clients, and personal accounts use the `/consumers` endpoint (they sign in again on the device). Whether the app-folder permission applies to personal accounts through Graph is not confirmed. Google's device flow has its own allowed-scopes list, and whether `drive.file` / `drive.appdata` are on it is not confirmed.
- [x] Findings written into ADR-0035.
- [ ] Run on the phone, if the user can try it.

## Decisions & notes (append-only, dated)
- 2026-12-02: The user wants plugins from the start, also for the local file provider. Local file provider stays built in but uses the same interface (it needs OS file access, so a sandbox adds nothing); recorded in ADR-0035.

## Progress log (append-only, dated)
- 2026-12-02: ADR-0035 proposed, task created.
- 2026-12-02: Spike run (scratch crates outside the repo). Results above and in ADR-0035. Status stays in-progress until the user answers.

## Progress log addendum
- 2026-12-03: **Provider interface and registry built** (no plugins yet). `mfa_sync::ProviderKind` (kind name, label, `open`, `location`) and `ProviderRegistry` (register, open, location, kinds; a kind registered again replaces the earlier); `FileKind` is built in to mfa-sync, `DocumentKind` in the shell (holds the phone's document access). The shell's `SyncFile`/`AnyProvider` enums are gone: `SyncFile` is now only what the file dialog hands out and turns into a `ProviderConfig`; the service keeps a registry (`providers`) and opens a target's provider from the vault's stored config. `Box<dyn StorageProvider>` implements the trait. Behaviour unchanged: core, mfa-sync and shell tests green, clippy and fmt clean. `sync_file_chosen` now returns the location text, so the command no longer asks the file for it.

## Next step
Decide ADR-0035 with the user. Then, in order: the host abilities (web requests with token injection, saved settings) as a Rust trait with a fake, the wasm host behind `ProviderKind`, a real sign-in test with a Microsoft app the user registers. Nothing of that is started.
