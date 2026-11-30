# ADR-0027: Protecting the local vault: a new vault key on every password change

- Status: accepted (2026-11-30; user: "yes, new vault key on password change")
- Date: 2026-11-30
- Related tasks: TASK-0028, TASK-0027, TASK-0013
- Replaces parts of: ADR-0011 (a password change rewraps only the slot), ADR-0016 (the biometric wrap
  of the vault key stays valid across a password change)

## Context
Changing the device password rewraps the vault key and keeps it. Whoever has an old copy of the
vault and its password has that key, which also opens every later copy. (User, 2026-11-30.) Could
the local vault use a second secret, as sync does (ADR-0018), with a way to export and change it?

Nothing done afterwards protects what an opened old copy already holds: its account secrets, and
with sync on the sync master key and sync secret (ADR-0018). Only new secrets at each service,
and a new sync master key, replace those.

## Options considered
Against the old copy opening later ones:
1. **A new vault key on every password change**, the body encrypted again. The vault is small and
   is encrypted on every save anyway. The biometric wrap holds the old key, so biometric unlock
   must be set up again.
2. A second secret alone. Does not help: the old copy's holder who has it too still gets the
   unchanged vault key.

Against a copied file whose password is guessed or leaked:
- a. Nothing more than the password and Argon2id (today).
- b. A second secret kept in a file beside the vault. Copied together with it; little gain.
- c. A second secret kept by the device (Android Keystore, Windows DPAPI or TPM and the like),
  with a recovery sheet. Copies of the file alone become useless. Needs a new vault format, work
  per platform, and loses the vault if the device's store is lost and there is no sheet. Whether
  it stops software running as the user depends on the platform's store.
- d. A second secret the user supplies at each unlock (typed, or a removable key). Strong,
  tiresome.

## Decision
Option 1: every device password change makes a new vault key and encrypts the body under it.
Biometric unlock is turned off, because its wrap holds the old key. The file format is unchanged.

Not decided here: a second secret. c is worth its own decision after sync, as something the user
turns on.

## Consequences
+ After a password change an old copy and password no longer open newer copies.
- Biometric unlock has to be turned on again after a password change.
- The user must still be told what a change cannot undo.
