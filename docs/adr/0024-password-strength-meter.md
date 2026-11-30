# ADR-0024: New passwords are rated, and must be at least "Fair"

- Status: proposed
- Date: 2026-11-30
- Related tasks: TASK-0026, TASK-0017

## Context
(User, 2026-11-30.) Where a password is created, the app should show how strong it is. Someone
holding the vault or the sync file can only guess passwords offline (ADR-0011, ADR-0018), so the
password's strength carries much of the protection.

## Options considered
Estimating:
1. Our own rules (length, digits, symbols). Rates `Password1!` well. Misleading.
2. zxcvbn in the UI (`zxcvbn-ts`). Ships its word lists in the page bundle, and only the UI can
   use it.
3. **zxcvbn in the core (`zxcvbn` crate, MIT).** One estimator for every front end. The UI asks
   through a command while the user types.

Effect:
- a. Advice only.
- b. **Refuse new passwords below "Fair" (score 2).** An estimate that is wrong then takes a
  choice away, and one that is too kind still lets a weak password through.
- c. Require "Good" or better. Safer against offline guessing, harder to satisfy.

## Decision
Options 3 and b (user, 2026-11-30: no password that is not at least fair). The core returns a
score from 0 to 4 and, where the library has one, its warning. Words naming the app count as
guessable. The core refuses a score below 2 wherever a password is chosen: creating a vault,
changing the device password, and setting a sync password (turning sync on, a new master key,
changing it, repairing the file). Passwords already in use are never held to this: not when
unlocking or joining sync. The minimum lengths stay (device 8, in the UI; sync 12, in the core).
The UI shows the score in words as well as a bar, only where a new password is set.

## Consequences
+ Common passwords, words, patterns and dates are rated low and refused.
- "Fair" is a low bar (about a million to a hundred million guesses by the library's measure).
  Whoever copies the vault or sync file can guess offline, slowed only by Argon2id.
- The library's word lists and warnings are mostly English; other weak passwords may be rated
  too high. Only the first 100 characters are rated.
- While a new password is typed, more copies of it exist in the app's memory: one per request
  from the UI, and the library's own, which it does not wipe. Our copy in Rust is wiped. Nothing
  is logged, stored or sent outside the app.
- More dependencies and word lists in every build.
