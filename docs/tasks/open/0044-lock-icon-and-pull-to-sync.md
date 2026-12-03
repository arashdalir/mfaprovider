# TASK-0044: Lock as an icon; pull down to sync

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: ADR-0032

## Goal
The Lock button is an icon like the sync one. Pulling the list down at its top runs a sync, mainly on the phone.

## Acceptance criteria
- [x] Lock is an icon button still named "Lock".
- [x] Pull down past a threshold at the top of the list runs Sync now and says how it went; not while dragging by a handle, not when sync is off.
- [ ] Tests; tried by the user on the phone.

## Progress log (append-only, dated)
- 2026-12-03: Task created.
- 2026-12-03: Built, tests green. User on the phone: pull to sync works; asked for a bold, state-coloured message (done). Touch only (no mouse gesture). Not tried on a device; not yet on the phone.

## Next step
Install on the phone when the user says; user tries it.
