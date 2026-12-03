# TASK-0041: Sync around a short visit (ADR-0038)

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: ADR-0038

## Goal
Codes show at once; changes are uploaded after locking without keys; sync files are fetched in the background and merged at the next unlock.

## Acceptance criteria
- [x] Wait screen removed; the look and the notice stay.
- [ ] The upload is sealed on locking when something is unsent.
- [ ] It is written after locking, only over the version it came from; otherwise dropped.
- [ ] Background fetch of the encrypted files; merge from the copy at unlock.
- [ ] Tried on the user's phone.

## Decisions & notes (append-only, dated)
- 2026-12-03: The user agreed to the plan and asked to test on the phone.
- 2026-12-03: Another session touched the repo at 20:10-20:11 (phase 2 of ADR-0037: `sync_displaced_tests.rs`, not wired into the build). This task does not touch core until that is cleared up.

## Progress log (append-only, dated)
- 2026-12-03: Step 1 done (UI only). Known limit: if the automatic unlock round merges before the look reads the file, no notice is shown. Debug APK built 20:15 and installed on the phone (kept the app data); not opened by the assistant.

## Next step
Install on the phone and collect the user's findings; then steps 2 and 3.
