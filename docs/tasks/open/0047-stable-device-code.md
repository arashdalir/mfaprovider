# TASK-0047: A device password name that survives a reinstall

- Status: in-progress
- Created: 2026-12-03
- Updated: 2026-12-03
- Related ADRs: ADR-0021

## Goal
The code in `mfa-provider device password (<kind>-<code>)` is the same after a reinstall.

## Acceptance criteria
- [ ] Code is a one-way hash of the Android ID or the Windows machine id; the id never reaches the page.
- [ ] Falls back to the random stored code where there is no id.
- [ ] Tried: reinstall on the phone gives the same name.

## Progress log (append-only, dated)
- 2026-12-03: Task created (user chose the hashed id; sync password and secret keep fixed names).

## Next step
Build it.

- 2026-12-03: Built (shell 242, UI 404, clippy, typecheck, lint, cargo deny clean). In version 0.1.0, the first under the rule of one minor version per finished phase (user, 2026-12-03), together with TASK-0034 icon states, 0042, 0043, 0044, 0045.
