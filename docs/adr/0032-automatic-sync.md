# ADR-0032: Automatic sync rounds

- Status: accepted
- Date: 2026-12-02 (accepted the same day; user: "i accept adr 32, with a slight change", see the icon rule)
- Related tasks: TASK-0034
- Refines: ADR-0018, ADR-0019 (rounds), ADR-0029 (phone files)

## Context
(User request, 2026-12-02: "an automatic sync option that would maybe sync after each update".) Today a round runs only when the user presses **Sync now**. A round needs the unlocked vault, because the sync secret and the master key live inside it; and nothing tells a device that the file changed, so a device has to look.

## Decision (proposed)
A sync round runs by itself, **only while the vault is unlocked and sync is on**, when:
1. **A change was made here:** a few seconds after the last change (so editing several fields makes one round).
2. **The vault is unlocked, and when the app comes back to the screen.**
3. **A set time has passed** since the last round (to pick up changes from other devices). The interval is a setting: 1, 5, 15 or 30 minutes; default 5.

Rules:
- **Not while locked, and not in the background.** Nothing runs when the app is locked or closed, because the keys are not available then (by design, ADR-0016, ADR-0027). A change made just before the app locks is saved locally at once and syncs after the next unlock. A round is never started just to lock later.
- **Runs in the shell** (the idle ticker that already exists), not in the page, so that it also works while the page is throttled.
- **Never blocks the screens.** The file is read and written while the vault service is not held (today a manual round holds it, which freezes the app while a slow cloud file is read). A round becomes: read, then merge under the service, then write only if the file is still the version that was read; if not, the round is simply tried again at the next trigger.
- **Quiet failures.** An error does not pop up. The Sync screen and the menu show the last good time and the last problem ("could not reach the file since 11:50"). After a failure the next try waits longer (1, 2, 4 … up to 30 minutes), and a successful round or **Sync now** resets that.
- **Warnings still count.** The warnings of a round (older file than seen, an old sync password coming back) stay on the Sync screen until the user has seen them, and the menu shows a mark.
- **One round at a time;** a trigger that arrives during a round is remembered and runs afterwards.
- **A setting per device,** "Sync automatically" (default **on** once sync is on), kept with the device's own settings, not in the vault and not synced: a phone may want it off to save battery.
- **An icon shows when the device is not in step (the user's change).** On every device, while sync is on, an icon in the app's top bar (beside Lock) appears whenever automatic sync is off, or this device has changes that are not yet synced (including after a failed round). It is hidden when everything is synced. Tapping it opens the Sync screen with the reason and **Sync now**. To know this after a restart, the device keeps in its sync state (never shared) the time of the vault the last good round covered; a vault saved after that is "not yet synced".
- **Manual sync stays.** **Sync now** always works and says what happened.

## Consequences
+ Changes reach other devices without pressing anything, within the interval plus the cloud app's own delay.
- It is "while the app is open and unlocked", not true background sync. On a phone the user must open the app to receive changes. True background sync would need the vault key while locked, which this app deliberately does not keep.
- More file access: a cloud app may be asked to read the file every few minutes while the app is open. The interval is a setting for that reason.
- Two devices writing at nearly the same time still merge (every device merges, none replaces), but a short window with an old file in the cloud is possible (ADR-0029).
- Moving the file read and write out of the service is a change to the shell's sync code and its tests, and to the round in `mfa-sync` (read, merge, conditional write).
- Desktop file watching (a round the moment the file changes) is possible later and is not part of this decision.
