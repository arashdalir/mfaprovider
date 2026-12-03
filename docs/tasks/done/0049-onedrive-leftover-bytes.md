# TASK-0049: OneDrive leaves the old tail on a shorter sync file

- Status: done
- Created: 2026-12-04
- Updated: 2026-12-04
- Related ADRs: ADR-0040

## Goal
A rewrite that OneDrive does not truncate no longer makes the sync file unreadable.

## Acceptance criteria
- [x] Reader ignores bytes after the declared end; shorter files still refused; spec updated.
- [x] Phone write truncates explicitly and checks by reading back.
- [x] Version 0.2.0 on phone and PC; user confirms sync works after a change on the phone.

## Progress log (append-only, dated)
- 2026-12-03 23:59: Cause confirmed (declared 15529, actual 16553). With the user's go-ahead the damaged file was copied to `Documents/mfa-provider-backups/` and cut to 15529 bytes.
- 2026-12-04: Reader fixed with a test, spec updated, Kotlin write truncates and reads back (compiled, not run), version 0.2.0 (also carries TASK-0048). Core 336, shell 242, clippy clean; APK built, not installed.

## Next step
User: "it works now" (2026-12-04). The delayed upload is separate (TASK-0030, ADR-0035).
