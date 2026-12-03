# TASK-0042: Merge two folders

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: ADR-0039 (accepted)

## Goal
Two folders (typically both "Work" after a join) can be merged into one, with duplicates handled as ADR-0039 says.

## Acceptance criteria
- [x] Core: preview and apply of a folder merge, with tests, also across sync targets.
- [x] UI: "Merge into…", preview with duplicates, hint for equal names.
- [ ] Tried by the user on PC and phone.

## Decisions & notes (append-only, dated)
- 2026-12-03: Requested by the user after joining a sync: "we should allow folders to be merged together".

## Progress log (append-only, dated)
- 2026-12-03: Task and ADR-0039 written.
- 2026-12-03: ADR accepted by the user; building core, shell, UI.
- 2026-12-03: Built. Core `folder_merge.rs` (plan, merge; new ids for what leaves a sync file), commands `preview_folder_merge` / `merge_folders`, "Merge into…" in the folder editor, hint for two folders with one name. Core 334, shell 241, UI 395; clippy, typecheck, lint, build clean. Not tried in a real window.
- 2026-12-03: Seen while reading the code, **unverified**: moving single accounts (not a folder merge or "Keep in") into a folder of another sync target keeps their id, so the old file keeps a copy. Check with a test.
- 2026-12-03: Debug APK with the merge installed on the phone (data kept); not opened by the assistant.

## Next step
User tries the merge on PC and phone. Then check the single-account move across targets.
