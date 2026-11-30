# ADR-0024: A password strength meter that advises and does not block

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
- a. **Advice only.** The minimum lengths stay as they are (device 8, sync 12).
- b. Refuse passwords below a score. An estimate that is wrong then locks a user out of their
  own choice, mostly for languages its word lists do not cover.

## Decision
Options 3 and a. The core returns a score from 0 to 4 and, where the library has one, its
warning. Words naming the app count as guessable. The UI shows the score in words as well as a
bar, only where a new password is set, and never where an existing one is typed.

## Consequences
+ Common passwords, words, patterns and dates are rated low.
- The library's word lists and warnings are mostly English; other weak passwords may be rated
  too high. Only the first 100 characters are rated.
- While a new password is typed, more copies of it exist in the app's memory: one per request
  from the UI, and the library's own, which it does not wipe. Our copy in Rust is wiped. Nothing
  is logged, stored or sent outside the app.
- More dependencies and word lists in every build.
