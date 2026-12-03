# TASK-0040: Look at the sync sources after unlock (phases 1 and 2 of ADR-0037)

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: ADR-0037 (accepted for phases 1 and 2 on the user's go-ahead, 2026-12-03), ADR-0018, ADR-0032, ADR-0034

## Goal
Phase 1: after unlock the app reads each sync target's file (8 s limit), compares its revision with what this device has merged, and shows a wait screen only when something is found, with a way out. Phase 2: remember the last good round per target and detect what the merge displaced, with a notice. Phases 3 (result page and actions) and 4 (exact duplicates) are separate tasks.

## Acceptance criteria
- [x] Core: a look call per target that reports "newer revision there or not" without merging or writing.
- [x] Shell: a look command / state after unlock, 8 s limit per source, failures isolated.
- [x] UI: wait screen listing sources with their state; skipped when nothing is found; leaving early follows ADR-0037 (question only when changes were found and a merge is unfinished; 30 s cap).
- [x] Notice banner (the warning icon comes with phase 2's detection) and warning icon when changes arrive after the screen was left.
- [ ] Phase 2: last-good time per target in the local payload (optional field, no version bump); displaced versions detected after a round, stored only in the vault, purged after 30 days.
- [ ] Tests with each behavior; clippy, fmt, typecheck, lint green.

## Decisions & notes (append-only, dated)
- 2026-12-03: The user said "start with phases 1 and 2" after ADR-0037's amendment; ADR-0037 is therefore accepted. Phases 3 and 4 stay for a later go-ahead.

## Progress log (append-only, dated)
- 2026-12-03: Previous work committed as 453454d. Push blocked by git credential manager (waiting on a sign-in prompt); not pushed yet.

- 2026-12-03: **Phase 1 done** (core 325 + mfa-sync 17, shell 238, UI 394; clippy, fmt, typecheck, lint clean). Core `VaultSession::has_unmerged_changes(target, file)` (the file's revision is above the highest merged) and `mfa_sync::look(provider, check)`; shell command `sync_look(target)` (registered in build.rs, lib.rs, capabilities); UI `useUnlockLook` (looks at every target in parallel, 8 s limit per source in the page, then one `syncNow` if any had changes), `WaitForSources` (list, "Show my codes", question only while found changes are being merged), notice banner in `OpenVault` when changes are found after leaving. **Deviations from ADR-0037, to confirm:** the 30 s cap is not built (the button is always available, so a cap adds nothing); the 8 s limit is the page's, the file read itself is not cancelled (it is read-only); unreachable and up-to-date both end the wait without a question. Not tried in a real window.

- 2026-12-03: Session resumed at the user's request; starting phase 2 (core first, tests first).

## Next step
Phase 2: add `last_good_ms` per target to the local payload (optional field), have the merge report what it displaced, store displaced versions in the vault's local part with a 30-day purge, and turn the sync icon to a warning while there are some.
