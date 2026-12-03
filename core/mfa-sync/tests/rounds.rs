//! Two devices syncing through a provider, including one that misbehaves.

use std::cell::Cell;
use std::rc::Rc;

use mfa_core::otp::{OtpRegistry, Params};
use mfa_core::secret::Secret;
use mfa_core::vault::{
    Clock, KdfParams, LockPolicy, MemoryStorage, NewEntry, ProviderConfig, Rng, SyncError,
    SyncFileError, SyncId, VaultSession,
};
use mfa_sync::{MemoryProvider, RoundError, RoundOutcome, StorageProvider};

const DEVICE_PASSWORD: &str = "a device password";
const SYNC_PASSWORD: &str = "a long sync passphrase";
const NEW_SYNC_PASSWORD: &str = "the changed sync passphrase";

struct CountingRng(u8);

impl Rng for CountingRng {
    fn fill_bytes(&mut self, destination: &mut [u8]) {
        for byte in destination {
            *byte = self.0;
            self.0 = self.0.wrapping_add(1);
        }
    }
}

#[derive(Clone, Default)]
struct TestClock(Rc<Cell<u64>>);

impl TestClock {
    fn tick(&self) {
        self.0.set(self.0.get() + 1000);
    }
}

impl Clock for TestClock {
    fn unix_ms(&self) -> i64 {
        1_700_000_000_000 + i64::try_from(self.0.get()).unwrap()
    }

    fn monotonic_ms(&self) -> u64 {
        self.0.get()
    }
}

type Device = VaultSession<MemoryStorage, TestClock, CountingRng>;

/// These tests have one target; the rounds without naming it.
fn only_target(device: &mut Device) -> SyncId {
    device.data().unwrap().default_target().unwrap()
}

fn sync_round(
    device: &mut Device,
    provider: &mut MemoryProvider,
) -> Result<RoundOutcome, RoundError> {
    let target = only_target(device);
    mfa_sync::sync_round(device, target, provider)
}

fn change_password_round(
    device: &mut Device,
    provider: &mut MemoryProvider,
    device_password: &str,
    new_password: &str,
    kdf: KdfParams,
) -> Result<RoundOutcome, RoundError> {
    let target = only_target(device);
    mfa_sync::change_password_round(device, target, provider, device_password, new_password, kdf)
}

fn move_round(
    device: &mut Device,
    from: &mut MemoryProvider,
    to: &mut MemoryProvider,
    device_password: &str,
    new_place: ProviderConfig,
) -> Result<(), RoundError> {
    let target = only_target(device);
    mfa_sync::move_round(device, target, from, to, device_password, new_place)
}

struct Pair {
    first: Device,
    second: Device,
    cloud: MemoryProvider,
    clock: TestClock,
}

fn config() -> ProviderConfig {
    ProviderConfig::new("memory", [])
}

fn device(seed: u8, clock: &TestClock) -> Device {
    let mut device = VaultSession::new(
        MemoryStorage::new(),
        clock.clone(),
        CountingRng(seed),
        LockPolicy::default(),
    );
    device.create(DEVICE_PASSWORD, KdfParams::MINIMUM).unwrap();
    device
}

/// Device 1 turned sync on; device 2 joined.
fn pair() -> Pair {
    let clock = TestClock::default();
    let (mut first, mut second) = (device(1, &clock), device(100, &clock));
    let mut cloud = MemoryProvider::new();

    let setup = first
        .prepare_new_sync(SYNC_PASSWORD, config(), KdfParams::MINIMUM)
        .unwrap();
    cloud.create(setup.file()).unwrap();
    let secret = setup.sync_secret().clone();
    first.commit_new_sync(setup).unwrap();

    let found = cloud.read().unwrap().unwrap();
    let join = second
        .prepare_join(&found.bytes, secret, SYNC_PASSWORD, config())
        .unwrap();
    assert!(second.commit_join(join).unwrap().upload.is_none());

    Pair {
        first,
        second,
        cloud,
        clock,
    }
}

fn add(device: &mut Device, name: &str) {
    let entry = NewEntry {
        otp_type: "totp".into(),
        issuer: "Example".into(),
        account: name.into(),
        secret: Secret::new(name.repeat(10).into_bytes()),
        params: Params::new(),
        icon: None,
        tags: Vec::new(),
        notes: String::new(),
    };
    device
        .add_entry(entry, &OtpRegistry::with_builtins())
        .unwrap();
}

fn names(device: &mut Device) -> Vec<String> {
    let mut names: Vec<String> = device
        .data()
        .unwrap()
        .entries
        .iter()
        .map(|entry| entry.account.clone())
        .collect();
    names.sort();
    names
}

#[test]
fn an_account_added_on_one_device_arrives_on_the_other() {
    let mut pair = pair();
    add(&mut pair.first, "new");

    let sent = sync_round(&mut pair.first, &mut pair.cloud).unwrap();
    let received = sync_round(&mut pair.second, &mut pair.cloud).unwrap();

    assert!(sent.wrote && !sent.local_changed);
    assert!(received.local_changed && !received.wrote);
    assert_eq!(names(&mut pair.second), ["new"]);
}

#[test]
fn a_round_with_nothing_new_writes_nothing() {
    let mut pair = pair();
    let before = pair.cloud.contents();
    let outcome = sync_round(&mut pair.first, &mut pair.cloud).unwrap();
    assert!(!outcome.wrote);
    assert_eq!(pair.cloud.contents(), before);
}

#[test]
fn a_write_by_the_other_device_in_between_is_merged_not_replaced() {
    let mut pair = pair();
    add(&mut pair.first, "mine");
    add(&mut pair.second, "theirs");
    let before = pair.cloud.contents();
    sync_round(&mut pair.second, &mut pair.cloud).unwrap();
    let after_theirs = pair.cloud.contents().unwrap();
    pair.cloud.set_contents(before);
    pair.cloud.change_before_next_write(after_theirs);

    let outcome = sync_round(&mut pair.first, &mut pair.cloud).unwrap();

    assert!(outcome.wrote && outcome.local_changed);
    sync_round(&mut pair.second, &mut pair.cloud).unwrap();
    assert_eq!(names(&mut pair.first), ["mine", "theirs"]);
    assert_eq!(names(&mut pair.second), ["mine", "theirs"]);
}

#[test]
fn a_file_that_keeps_changing_is_given_up_on_without_losing_anything() {
    let mut pair = pair();
    add(&mut pair.first, "mine");
    pair.cloud.keep_conflicting(true);

    let result = sync_round(&mut pair.first, &mut pair.cloud);

    assert_eq!(result, Err(RoundError::KeepsChanging));
    pair.cloud.keep_conflicting(false);
    assert!(sync_round(&mut pair.first, &mut pair.cloud).unwrap().wrote);
}

#[test]
fn a_change_lost_to_an_old_copy_returns_at_that_devices_next_round() {
    let mut pair = pair();
    let old_copy = pair.cloud.contents();
    add(&mut pair.first, "first-device");
    sync_round(&mut pair.first, &mut pair.cloud).unwrap();

    pair.clock.tick();
    pair.cloud.set_contents(old_copy);
    add(&mut pair.second, "second-device");
    sync_round(&mut pair.second, &mut pair.cloud).unwrap();

    let healed = sync_round(&mut pair.first, &mut pair.cloud).unwrap();
    sync_round(&mut pair.second, &mut pair.cloud).unwrap();
    assert!(healed.wrote);
    assert_eq!(names(&mut pair.first), ["first-device", "second-device"]);
    assert_eq!(names(&mut pair.second), ["first-device", "second-device"]);
}

#[test]
fn a_half_written_file_is_reported_and_left_alone() {
    let mut pair = pair();
    add(&mut pair.first, "mine");
    pair.cloud.interrupt_next_write();

    let interrupted = sync_round(&mut pair.first, &mut pair.cloud);
    let half = pair.cloud.contents();
    let next = sync_round(&mut pair.second, &mut pair.cloud);

    assert!(matches!(interrupted, Err(RoundError::Provider(_))));
    assert!(matches!(
        next,
        Err(RoundError::Sync(SyncError::File(
            SyncFileError::InvalidHeader
        )))
    ));
    assert_eq!(pair.cloud.contents(), half);
    assert_eq!(names(&mut pair.first), ["mine"]);
}

#[test]
fn a_missing_file_is_reported_and_not_created() {
    let mut pair = pair();
    pair.cloud.set_contents(None);

    assert_eq!(
        sync_round(&mut pair.first, &mut pair.cloud),
        Err(RoundError::Missing)
    );
    assert_eq!(pair.cloud.contents(), None);
}

#[test]
fn after_a_password_change_an_old_copy_coming_back_is_reported() {
    let mut pair = pair();
    let old_copy = pair.cloud.contents();
    let changed = change_password_round(
        &mut pair.first,
        &mut pair.cloud,
        DEVICE_PASSWORD,
        NEW_SYNC_PASSWORD,
        KdfParams::MINIMUM,
    )
    .unwrap();
    pair.cloud.set_contents(old_copy);

    let outcome = sync_round(&mut pair.first, &mut pair.cloud).unwrap();

    assert!(changed.wrote);
    assert!(outcome.old_password_returned);
}

#[test]
fn a_password_change_that_could_not_be_written_is_not_watched_for() {
    let mut pair = pair();
    pair.cloud.keep_conflicting(true);
    let changed = change_password_round(
        &mut pair.first,
        &mut pair.cloud,
        DEVICE_PASSWORD,
        NEW_SYNC_PASSWORD,
        KdfParams::MINIMUM,
    );
    pair.cloud.keep_conflicting(false);

    let outcome = sync_round(&mut pair.first, &mut pair.cloud).unwrap();

    assert_eq!(changed, Err(RoundError::KeepsChanging));
    assert!(!outcome.old_password_returned);
}

fn elsewhere() -> ProviderConfig {
    ProviderConfig::new("memory", [("place", "elsewhere")])
}

fn relocate(
    device: &mut Device,
    from: &mut MemoryProvider,
    to: &mut MemoryProvider,
) -> Result<(), RoundError> {
    move_round(device, from, to, DEVICE_PASSWORD, elsewhere())
}

#[test]
fn moving_copies_the_file_and_a_second_device_follows_without_overwriting_it() {
    let mut pair = pair();
    let mut new_place = MemoryProvider::new();

    relocate(&mut pair.first, &mut pair.cloud, &mut new_place).unwrap();
    assert_eq!(new_place.contents(), pair.cloud.contents());
    add(&mut pair.first, "after the move");
    sync_round(&mut pair.first, &mut new_place).unwrap();
    let moved = new_place.contents();

    relocate(&mut pair.second, &mut pair.cloud, &mut new_place).unwrap();
    assert_eq!(new_place.contents(), moved);
    sync_round(&mut pair.second, &mut new_place).unwrap();
    assert_eq!(names(&mut pair.second), ["after the move"]);
}

#[test]
fn a_wrong_device_password_writes_nothing_to_the_new_place() {
    let mut pair = pair();
    let mut new_place = MemoryProvider::new();

    let refused = move_round(
        &mut pair.first,
        &mut pair.cloud,
        &mut new_place,
        "not it",
        elsewhere(),
    );

    assert!(matches!(refused, Err(RoundError::Sync(_))));
    assert_eq!(new_place.contents(), None);
}

#[test]
fn another_file_at_the_new_place_is_left_alone_and_the_device_stays() {
    let mut pair = pair();
    let mut new_place = MemoryProvider::new();
    new_place.set_contents(Some(b"somebody's file".to_vec()));

    let refused = relocate(&mut pair.first, &mut pair.cloud, &mut new_place);

    assert!(matches!(refused, Err(RoundError::Sync(SyncError::File(_)))));
    assert_eq!(new_place.contents(), Some(b"somebody's file".to_vec()));
    assert_eq!(provider_only(&mut pair.first), Ok(config()));
}

#[test]
fn with_no_file_in_either_place_there_is_nothing_to_move() {
    let mut pair = pair();
    pair.cloud.set_contents(None);

    let refused = relocate(&mut pair.first, &mut pair.cloud, &mut MemoryProvider::new());

    assert_eq!(refused, Err(RoundError::Missing));
    assert_eq!(provider_only(&mut pair.first), Ok(config()));
}

#[test]
fn an_interrupted_copy_leaves_the_device_where_it_was() {
    let mut pair = pair();
    let mut new_place = MemoryProvider::new();
    new_place.interrupt_next_write();

    let refused = relocate(&mut pair.first, &mut pair.cloud, &mut new_place);

    assert!(matches!(refused, Err(RoundError::Provider(_))));
    assert_eq!(provider_only(&mut pair.first), Ok(config()));
}

fn provider_only(device: &mut Device) -> Result<ProviderConfig, SyncError> {
    let target = only_target(device);
    device.sync_provider(target)
}

/// Notes when the provider is read or written and when the vault is used, to show that the two
/// never overlap: a caller can release the vault while a file is accessed.
mod holding_the_vault {
    use std::cell::RefCell;

    use mfa_core::vault::{SyncStep, Upload};
    use mfa_sync::{drive_round, RoundSteps};

    use super::*;

    type Log = Rc<RefCell<Vec<&'static str>>>;

    struct LoggingProvider(MemoryProvider, Log);

    impl StorageProvider for LoggingProvider {
        fn guarantees(&self) -> mfa_sync::Guarantees {
            self.0.guarantees()
        }

        fn read(&mut self) -> Result<Option<mfa_sync::Snapshot>, mfa_sync::ProviderError> {
            self.1.borrow_mut().push("read");
            self.0.read()
        }

        fn replace(
            &mut self,
            bytes: &[u8],
            expected: &mfa_sync::Version,
        ) -> Result<mfa_sync::Version, mfa_sync::ProviderError> {
            self.1.borrow_mut().push("write");
            self.0.replace(bytes, expected)
        }

        fn create(&mut self, bytes: &[u8]) -> Result<mfa_sync::Version, mfa_sync::ProviderError> {
            self.0.create(bytes)
        }
    }

    struct LoggingSteps<'a>(&'a mut Device, SyncId, Log);

    impl RoundSteps for LoggingSteps<'_> {
        fn merge(&mut self, file: &[u8]) -> Result<SyncStep, SyncError> {
            self.2.borrow_mut().push("merge");
            self.0.sync(self.1, file)
        }

        fn record(&mut self, upload: &Upload) -> Result<(), SyncError> {
            self.2.borrow_mut().push("record");
            self.0.record_upload(upload)
        }
    }

    #[test]
    fn a_round_uses_the_vault_only_between_file_accesses() {
        let mut pair = pair();
        add(&mut pair.first, "new");
        let log = Log::default();
        let target = only_target(&mut pair.first);
        let mut logging = LoggingProvider(pair.cloud, log.clone());

        let outcome = drive_round(
            &mut logging,
            &mut LoggingSteps(&mut pair.first, target, log.clone()),
        )
        .unwrap();

        assert!(outcome.wrote);
        assert_eq!(*log.borrow(), ["read", "merge", "write", "record"]);
    }
}

#[test]
fn looking_reports_another_devices_write_and_leaves_the_file_and_vault_alone() {
    let mut pair = pair();
    let target = only_target(&mut pair.first);
    let look = |pair: &mut Pair| {
        mfa_sync::look(&mut pair.cloud, |file| {
            pair.first.has_unmerged_changes(target, file)
        })
    };
    assert_eq!(look(&mut pair), Ok(false));

    pair.clock.tick();
    add(&mut pair.second, "other");
    sync_round(&mut pair.second, &mut pair.cloud).unwrap();
    let file_before = pair.cloud.read().unwrap().unwrap().bytes;

    assert_eq!(look(&mut pair), Ok(true));
    assert_eq!(pair.cloud.read().unwrap().unwrap().bytes, file_before);
    sync_round(&mut pair.first, &mut pair.cloud).unwrap();
    assert_eq!(look(&mut pair), Ok(false));
}

#[test]
fn looking_at_a_missing_file_is_an_error_that_creates_nothing() {
    let mut pair = pair();
    let target = only_target(&mut pair.first);
    let mut empty = MemoryProvider::new();
    let found = mfa_sync::look(&mut empty, |file| {
        pair.first.has_unmerged_changes(target, file)
    });
    assert_eq!(found, Err(RoundError::Missing));
    assert!(empty.read().unwrap().is_none());
}
