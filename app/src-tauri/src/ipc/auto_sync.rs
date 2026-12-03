//! When a sync round should start by itself (ADR-0032). Only the rules live here: the caller
//! says what happened and when (in milliseconds on a monotonic clock) and asks whether a round
//! is due. Nothing here touches the vault, a file or a thread.

/// Edits that come in a burst make one round: it starts this long after the last of them.
pub const DEBOUNCE_MS: u64 = 5_000;
const FIRST_RETRY_MS: u64 = 60_000;
const LONGEST_WAIT_MS: u64 = 30 * 60_000;
pub const DEFAULT_INTERVAL_MINUTES: u32 = 5;
pub const INTERVAL_CHOICES_MINUTES: [u32; 4] = [1, 5, 15, 30];

use super::dto::SyncRoundView;
use super::error::{IpcError, IpcErrorCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoSyncSettings {
    pub enabled: bool,
    pub interval_minutes: u32,
}

impl Default for AutoSyncSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            interval_minutes: DEFAULT_INTERVAL_MINUTES,
        }
    }
}

impl AutoSyncSettings {
    fn interval_ms(self) -> u64 {
        u64::from(self.interval_minutes) * 60_000
    }
}

/// What the Sync screen says about the rounds so far: kept in memory only, and forgotten when the
/// vault locks.
#[derive(Debug, Default)]
pub struct SyncHealth {
    pub last_good_unix_ms: Option<i64>,
    pub problem: Option<Problem>,
    /// Warnings of any round since the user last saw them.
    pub older_than_seen: bool,
    pub old_password_returned: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problem {
    pub code: IpcErrorCode,
    pub since_unix_ms: i64,
}

impl SyncHealth {
    /// Notes how a round went. A round in which some target failed is a problem, though the
    /// others were synced.
    pub fn record(&mut self, result: &Result<SyncRoundView, IpcError>, now_unix_ms: i64) {
        let failure = match result {
            Ok(view) => view.failed.first().map(|failed| failed.code),
            Err(error) => Some(error.code),
        };
        if let Ok(view) = result {
            self.older_than_seen |= view.older_than_seen;
            self.old_password_returned |= view.old_password_returned;
        }
        match failure {
            None => {
                self.last_good_unix_ms = Some(now_unix_ms);
                self.problem = None;
            }
            Some(code) => {
                let since_unix_ms = self
                    .problem
                    .map_or(now_unix_ms, |earlier| earlier.since_unix_ms);
                self.problem = Some(Problem {
                    code,
                    since_unix_ms,
                });
            }
        }
    }

    pub fn warnings_seen(&mut self) {
        self.older_than_seen = false;
        self.old_password_returned = false;
    }
}

/// The next time a round is due, and what is known about whether this device is in step.
#[derive(Debug, Default)]
pub struct Schedule {
    settings: AutoSyncSettings,
    unlocked: bool,
    due_at: Option<u64>,
    /// When the latest edit's round is due. Unlike `due_at` a newer edit moves it later, so a
    /// burst of edits makes one round.
    edits_due_at: Option<u64>,
    running: bool,
    failures: u32,
    /// The user's edits seen so far, and how many the last good round started after.
    edits_seen: u64,
    edits_covered: Option<u64>,
}

impl Schedule {
    #[must_use]
    pub fn new(settings: AutoSyncSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    #[must_use]
    pub const fn settings(&self) -> AutoSyncSettings {
        self.settings
    }

    pub fn change_settings(&mut self, settings: AutoSyncSettings, now: u64) {
        let turned_on = settings.enabled && !self.settings.enabled;
        self.settings = settings;
        if turned_on {
            self.ask_for_round(now);
        } else if !settings.enabled {
            self.due_at = None;
            self.edits_due_at = None;
        }
    }

    /// Called often with whether the vault is unlocked now and how many edits the user has
    /// made since it was; works out what changed. Unlocking asks for a round at once.
    pub fn observe(&mut self, unlocked: bool, edit_count: u64, now: u64) {
        if unlocked && !self.unlocked {
            self.begin_unlocked(now);
        } else if !unlocked && self.unlocked {
            self.unlocked = false;
            self.due_at = None;
            self.edits_due_at = None;
            return;
        }
        if unlocked && edit_count != self.edits_seen {
            self.edits_seen = edit_count;
            if self.failures == 0 {
                self.edits_due_at = Some(now + DEBOUNCE_MS);
            }
        }
    }

    /// The app is on the screen again: look at the file now (unless a failure is being waited out).
    pub fn foregrounded(&mut self, now: u64) {
        if self.unlocked && self.failures == 0 {
            self.ask_for_round(now);
        }
    }

    #[must_use]
    pub fn is_due(&self, now: u64) -> bool {
        self.settings.enabled
            && self.unlocked
            && !self.running
            && [self.due_at, self.edits_due_at]
                .into_iter()
                .flatten()
                .any(|due| due <= now)
    }

    /// A round started by the schedule begins.
    pub fn started(&mut self) {
        self.running = true;
        self.due_at = None;
        self.edits_due_at = None;
    }

    /// The round started by the schedule is over, however it ended.
    pub fn stopped(&mut self) {
        self.running = false;
    }

    /// A round (the schedule's or the user's) ended. `edits_at_start` is the edit count when
    /// it began: edits made during the round are not covered by it.
    pub fn round_ended(&mut self, succeeded: bool, edits_at_start: u64, now: u64) {
        if succeeded {
            self.failures = 0;
            self.edits_covered = Some(edits_at_start);
            let next = now + self.settings.interval_ms();
            self.due_at = Some(self.due_at.map_or(next, |earlier| earlier.min(next)));
        } else {
            self.failures = self.failures.saturating_add(1);
            self.edits_covered = None;
            self.edits_due_at = None;
            self.due_at = Some(now + self.wait_after_failures());
        }
    }

    /// True when the last round succeeded and nothing was edited since it began.
    #[must_use]
    pub fn in_step(&self) -> bool {
        self.edits_covered == Some(self.edits_seen)
    }

    fn begin_unlocked(&mut self, now: u64) {
        self.unlocked = true;
        self.failures = 0;
        self.edits_seen = 0;
        self.edits_covered = None;
        self.ask_for_round(now);
    }

    fn ask_for_round(&mut self, at: u64) {
        self.due_at = Some(self.due_at.map_or(at, |earlier| earlier.min(at)));
    }

    fn wait_after_failures(&self) -> u64 {
        let doublings = self.failures.saturating_sub(1).min(16);
        (FIRST_RETRY_MS << doublings).min(LONGEST_WAIT_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = 60_000;

    fn unlocked_schedule() -> Schedule {
        let mut schedule = Schedule::new(AutoSyncSettings::default());
        schedule.observe(true, 0, 0);
        schedule
    }

    fn run_round(schedule: &mut Schedule, succeeded: bool, now: u64) {
        let edits = schedule.edits_seen;
        schedule.started();
        schedule.round_ended(succeeded, edits, now);
        schedule.stopped();
    }

    #[test]
    fn unlocking_asks_for_a_round_at_once() {
        let schedule = unlocked_schedule();
        assert!(schedule.is_due(0));
    }

    #[test]
    fn nothing_is_due_while_locked() {
        let mut schedule = Schedule::new(AutoSyncSettings::default());
        schedule.observe(false, 0, 0);
        assert!(!schedule.is_due(10 * MINUTE));
        schedule.foregrounded(0);
        assert!(!schedule.is_due(10 * MINUTE));
    }

    #[test]
    fn locking_cancels_what_was_due() {
        let mut schedule = unlocked_schedule();
        schedule.observe(false, 0, 1);
        assert!(!schedule.is_due(10 * MINUTE));
    }

    #[test]
    fn a_burst_of_edits_makes_one_round_after_the_last() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, true, 0);
        schedule.observe(true, 1, 1_000);
        schedule.observe(true, 2, 3_000);
        assert!(!schedule.is_due(3_000 + DEBOUNCE_MS - 1));
        assert!(schedule.is_due(3_000 + DEBOUNCE_MS));
    }

    #[test]
    fn a_later_edit_does_not_push_back_a_round_that_is_already_due() {
        let mut schedule = unlocked_schedule();
        schedule.observe(true, 1, 100);
        assert!(schedule.is_due(100));
    }

    #[test]
    fn after_a_good_round_the_next_comes_after_the_interval() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, true, 1_000);
        assert!(!schedule.is_due(1_000 + 5 * MINUTE - 1));
        assert!(schedule.is_due(1_000 + 5 * MINUTE));
    }

    #[test]
    fn the_interval_is_a_setting() {
        let mut schedule = unlocked_schedule();
        schedule.change_settings(
            AutoSyncSettings {
                enabled: true,
                interval_minutes: 30,
            },
            0,
        );
        run_round(&mut schedule, true, 0);
        assert!(!schedule.is_due(29 * MINUTE));
        assert!(schedule.is_due(30 * MINUTE));
    }

    #[test]
    fn only_one_round_runs_at_a_time() {
        let mut schedule = unlocked_schedule();
        schedule.started();
        schedule.observe(true, 1, 0);
        assert!(!schedule.is_due(DEBOUNCE_MS));
        schedule.round_ended(true, 0, DEBOUNCE_MS);
        schedule.stopped();
        assert!(
            schedule.is_due(DEBOUNCE_MS),
            "the edit made during the round is not forgotten"
        );
    }

    #[test]
    fn failures_wait_longer_each_time_up_to_half_an_hour() {
        let mut schedule = unlocked_schedule();
        let mut now = 0;
        let mut waits = Vec::new();
        for _ in 0..8 {
            run_round(&mut schedule, false, now);
            let wait = (0..=40 * MINUTE)
                .step_by(1_000)
                .find(|offset| schedule.is_due(now + offset))
                .unwrap();
            waits.push(wait / 1_000);
            now += wait;
        }
        assert_eq!(waits, [60, 120, 240, 480, 960, 1_800, 1_800, 1_800]);
    }

    #[test]
    fn edits_and_returning_to_the_app_do_not_cut_a_wait_after_a_failure_short() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, false, 0);
        schedule.observe(true, 1, 1_000);
        schedule.foregrounded(2_000);
        assert!(!schedule.is_due(FIRST_RETRY_MS - 1));
    }

    #[test]
    fn a_good_round_ends_the_waiting() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, false, 0);
        run_round(&mut schedule, true, FIRST_RETRY_MS);
        run_round(&mut schedule, false, 10 * MINUTE);
        assert!(schedule.is_due(11 * MINUTE), "back to the first wait");
    }

    #[test]
    fn coming_back_to_the_app_asks_for_a_round() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, true, 0);
        schedule.foregrounded(MINUTE);
        assert!(schedule.is_due(MINUTE));
    }

    #[test]
    fn nothing_is_due_with_automatic_sync_off_and_turning_it_on_asks_at_once() {
        let mut schedule = unlocked_schedule();
        let off = AutoSyncSettings {
            enabled: false,
            ..AutoSyncSettings::default()
        };
        schedule.change_settings(off, 0);
        assert!(!schedule.is_due(MINUTE));
        schedule.observe(true, 3, 0);
        assert!(!schedule.is_due(MINUTE));
        schedule.change_settings(AutoSyncSettings::default(), 2 * MINUTE);
        assert!(schedule.is_due(2 * MINUTE));
    }

    #[test]
    fn in_step_means_a_good_round_began_after_the_last_edit() {
        let mut schedule = unlocked_schedule();
        assert!(
            !schedule.in_step(),
            "nothing has been synced since unlocking"
        );
        run_round(&mut schedule, true, 0);
        assert!(schedule.in_step());
        schedule.observe(true, 1, 1_000);
        assert!(!schedule.in_step());
        run_round(&mut schedule, true, 2_000);
        assert!(schedule.in_step());
    }

    #[test]
    fn an_edit_during_a_round_leaves_the_device_out_of_step() {
        let mut schedule = unlocked_schedule();
        schedule.started();
        schedule.observe(true, 1, 100);
        schedule.round_ended(true, 0, 200);
        schedule.stopped();
        assert!(!schedule.in_step());
    }

    #[test]
    fn a_failed_round_is_out_of_step() {
        let mut schedule = unlocked_schedule();
        run_round(&mut schedule, true, 0);
        run_round(&mut schedule, false, 1_000);
        assert!(!schedule.in_step());
    }
}
