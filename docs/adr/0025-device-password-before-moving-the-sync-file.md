# ADR-0025: The device password before moving the sync file

- Status: accepted (user, 2026-11-30)
- Date: 2026-11-30
- Related tasks: TASK-0017
- Refines: ADR-0020 (which does not list moving the file). Changes none of its decisions.

## Context
ADR-0019 lets the sync file move to another place. Someone at an unlocked, unattended app could
point sync at a place of their own and receive the encrypted file from then on.

## Options considered
1. No extra check: the file stays encrypted under the same keys.
2. **Ask for the device password.**

## Decision
Option 2. The core asks for the device password before it changes where the sync file is, as it
does for the operations in ADR-0020. A fingerprint does not stand in for it.

## Consequences
+ The rule holds even if a screen forgets it.
- One more password prompt for a rare action.
