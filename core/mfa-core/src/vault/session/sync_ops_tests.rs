//! Devices that share a "cloud" file.

use std::time::Duration;

use super::*;
use crate::otp::{OtpRegistry, Params};
use crate::secret::Secret;
use crate::vault::entries::{EntryChanges, NewEntry};
use crate::vault::error::VaultError;
use crate::vault::session::LockPolicy;
use crate::vault::storage::MemoryStorage;
use crate::vault::test_support::{CountingRng, FakeClock};

const SYNC_PASSWORD: &str = "a long sync passphrase";
const HERE: &str = "cloud/vault.mfasync";
const THERE: &str = "/cloud/moved.mfasync";

/// These tests have one target; its operations without naming it.
trait OnlyTarget {
    fn only(&mut self) -> SyncId;
    fn sync_only(&mut self, file: &[u8]) -> Result<SyncStep, SyncError>;
    fn provider_only(&mut self) -> Result<ProviderConfig, SyncError>;
    fn prepare_new_master_key_only(
        &mut self,
        device_password: &str,
        sync_password: &str,
        provider: ProviderConfig,
        kdf: KdfParams,
    ) -> Result<PendingSyncSetup, SyncError>;
    fn prepare_move_only(
        &mut self,
        device_password: &str,
        provider: ProviderConfig,
    ) -> Result<PendingMove, SyncError>;
    fn disable_only(&mut self, device_password: &str) -> Result<(), SyncError>;
    fn reveal_only(&mut self, device_password: &str) -> Result<SyncSecret, SyncError>;
    fn change_sync_password_only(
        &mut self,
        device_password: &str,
        file: &[u8],
        new_password: &str,
        kdf: KdfParams,
    ) -> Result<SyncStep, SyncError>;
    fn replacement_sync_file_only(
        &mut self,
        device_password: &str,
        sync_password: &str,
        found: Option<&[u8]>,
        kdf: KdfParams,
    ) -> Result<Upload, SyncError>;
}

impl<S: Storage, C: Clock, R: Rng> OnlyTarget for VaultSession<S, C, R> {
    fn only(&mut self) -> SyncId {
        self.data()
            .ok()
            .and_then(VaultData::default_target)
            .unwrap_or([0; SYNC_ID_LENGTH])
    }

    fn sync_only(&mut self, file: &[u8]) -> Result<SyncStep, SyncError> {
        let target = self.only();
        self.sync(target, file)
    }

    fn provider_only(&mut self) -> Result<ProviderConfig, SyncError> {
        let target = self.only();
        self.sync_provider(target)
    }

    fn prepare_new_master_key_only(
        &mut self,
        device_password: &str,
        sync_password: &str,
        provider: ProviderConfig,
        kdf: KdfParams,
    ) -> Result<PendingSyncSetup, SyncError> {
        let target = self.only();
        self.prepare_new_master_key(target, device_password, sync_password, provider, kdf)
    }

    fn prepare_move_only(
        &mut self,
        device_password: &str,
        provider: ProviderConfig,
    ) -> Result<PendingMove, SyncError> {
        let target = self.only();
        self.prepare_move(target, device_password, provider)
    }

    fn disable_only(&mut self, device_password: &str) -> Result<(), SyncError> {
        let target = self.only();
        self.disable_sync(target, device_password, LeaveRecords::Keep)
    }

    fn reveal_only(&mut self, device_password: &str) -> Result<SyncSecret, SyncError> {
        let target = self.only();
        self.reveal_sync_secret(target, device_password)
    }

    fn change_sync_password_only(
        &mut self,
        device_password: &str,
        file: &[u8],
        new_password: &str,
        kdf: KdfParams,
    ) -> Result<SyncStep, SyncError> {
        let target = self.only();
        self.change_sync_password(target, device_password, file, new_password, kdf)
    }

    fn replacement_sync_file_only(
        &mut self,
        device_password: &str,
        sync_password: &str,
        found: Option<&[u8]>,
        kdf: KdfParams,
    ) -> Result<Upload, SyncError> {
        let target = self.only();
        self.replacement_sync_file(target, device_password, sync_password, found, kdf)
    }
}

struct Device {
    session: VaultSession<MemoryStorage, FakeClock, CountingRng>,
    storage: MemoryStorage,
    password: String,
}

fn at(path: &str) -> ProviderConfig {
    ProviderConfig::new("file", [("path", path)])
}

fn kdf() -> KdfParams {
    KdfParams::MINIMUM
}

/// Each device draws different "randomness" and has its own device password.
fn device(number: u8, clock: &FakeClock) -> Device {
    let storage = MemoryStorage::new();
    let policy = LockPolicy {
        idle_timeout: Some(Duration::from_secs(300)),
        ..LockPolicy::default()
    };
    let mut session = VaultSession::new(
        storage.clone(),
        clock.clone(),
        CountingRng(number.wrapping_mul(61)),
        policy,
    );
    let password = format!("device password {number}");
    session.create(&password, kdf()).unwrap();
    Device {
        session,
        storage,
        password,
    }
}

fn account(name: &str) -> NewEntry {
    NewEntry {
        otp_type: "totp".into(),
        issuer: "Example".into(),
        account: name.into(),
        secret: Secret::new(name.repeat(10).into_bytes()),
        params: Params::new(),
        icon: None,
        tags: Vec::new(),
        notes: String::new(),
    }
}

impl Device {
    fn add(&mut self, name: &str) {
        self.session
            .add_entry(account(name), &OtpRegistry::with_builtins())
            .unwrap();
    }

    fn names(&mut self) -> Vec<String> {
        let data = self.session.data().unwrap();
        let mut names: Vec<String> = data.entries.iter().map(|e| e.account.clone()).collect();
        names.sort();
        names
    }

    fn id_of(&mut self, name: &str) -> EntryId {
        let data = self.session.data().unwrap();
        data.entries.iter().find(|e| e.account == name).unwrap().id
    }

    /// Turns sync on and returns the new file and the secret.
    fn turn_on(&mut self, location: &str) -> (Vec<u8>, SyncSecret) {
        let pending = self
            .session
            .prepare_new_sync(SYNC_PASSWORD, at(location), kdf())
            .unwrap();
        let (file, secret) = (pending.file().to_vec(), pending.sync_secret().clone());
        self.session.commit_new_sync(pending).unwrap();
        (file, secret)
    }

    fn join(&mut self, cloud: &mut Vec<u8>, secret: &SyncSecret) {
        let pending = self
            .session
            .prepare_join(cloud, secret.clone(), SYNC_PASSWORD, at(HERE))
            .unwrap();
        let step = self.session.commit_join(pending).unwrap();
        self.write(cloud, step.upload);
    }

    /// One round including the write; returns whether anything was written.
    fn sync(&mut self, cloud: &mut Vec<u8>) -> (bool, SyncStep) {
        let step = self.session.sync_only(cloud).unwrap();
        let summary = SyncStep {
            upload: None,
            ..step
        };
        let wrote = step.upload.is_some();
        self.write(cloud, step.upload);
        (wrote, summary)
    }

    fn write(&mut self, cloud: &mut Vec<u8>, upload: Option<Upload>) {
        if let Some(upload) = upload {
            cloud.clone_from(&upload.file);
            self.session.record_upload(&upload).unwrap();
        }
    }

    /// A new master key at `location`; returns the new file and secret.
    fn new_master_key(&mut self, location: &str) -> (Vec<u8>, SyncSecret) {
        let pending = self
            .session
            .prepare_new_master_key_only(&self.password, SYNC_PASSWORD, at(location), kdf())
            .unwrap();
        let (file, secret) = (pending.file().to_vec(), pending.sync_secret().clone());
        self.session.commit_new_sync(pending).unwrap();
        (file, secret)
    }

    fn repair(&mut self, found: Option<&[u8]>) -> Result<Upload, SyncError> {
        self.session.replacement_sync_file_only(
            &self.password,
            "another long passphrase",
            found,
            kdf(),
        )
    }

    fn entries_in(&mut self, file: &[u8]) -> usize {
        let sync = self.session.data().unwrap().syncs.first().unwrap();
        let opened = open_with_master_key(&sync.sync_id, &sync.master_key, file).unwrap();
        opened.data.entries.len()
    }
}

struct Pair {
    first: Device,
    second: Device,
    cloud: Vec<u8>,
    secret: SyncSecret,
    clock: FakeClock,
}

/// Device 1 had "a" and turned sync on; device 2 joined with "b" of its own.
fn pair() -> Pair {
    let clock = FakeClock::new();
    let (mut first, mut second) = (device(1, &clock), device(2, &clock));
    first.add("a");
    let (mut cloud, secret) = first.turn_on(HERE);
    clock.advance_secs(1);
    second.add("b");
    second.join(&mut cloud, &secret);
    first.sync(&mut cloud);
    Pair {
        first,
        second,
        cloud,
        secret,
        clock,
    }
}

#[test]
fn turning_sync_on_changes_nothing_until_it_is_committed() {
    let mut first = device(1, &FakeClock::new());
    let before = first.storage.bytes();
    let pending = first
        .session
        .prepare_new_sync(SYNC_PASSWORD, at(HERE), kdf())
        .unwrap();
    assert_eq!(first.storage.bytes(), before);
    assert_eq!(first.session.sync_statuses(), Ok(vec![]));
    assert!(open_with_password(SYNC_PASSWORD, pending.sync_secret(), pending.file()).is_ok());
    first.session.commit_new_sync(pending).unwrap();
    let id = first.session.only();
    let expected = SyncStatus {
        id,
        name: DEFAULT_SYNC_NAME.into(),
        is_default: true,
        provider_kind: "file".into(),
        highest_revision: 1,
    };
    assert_eq!(first.session.sync_statuses(), Ok(vec![expected]));
}

#[test]
fn the_provider_settings_are_given_back_to_whoever_reads_and_writes_the_file() {
    let mut first = device(1, &FakeClock::new());
    assert_eq!(first.session.provider_only(), Err(SyncError::NotEnabled));
    first.turn_on(HERE);
    assert_eq!(first.session.provider_only(), Ok(at(HERE)));
}

#[test]
fn a_sync_password_needs_twelve_characters() {
    let mut first = device(1, &FakeClock::new());
    let short = first
        .session
        .prepare_new_sync("elevenchars", at(HERE), kdf());
    assert_eq!(short.unwrap_err(), SyncError::PasswordTooShort);
    let enough = first
        .session
        .prepare_new_sync("twelve chars", at(HERE), kdf());
    assert!(enough.is_ok());
}

#[test]
fn a_weak_sync_password_is_refused_however_long() {
    let mut first = device(1, &FakeClock::new());
    let weak = first
        .session
        .prepare_new_sync("passwordpassword", at(HERE), kdf());
    assert_eq!(weak.unwrap_err(), SyncError::PasswordTooWeak);
}

#[test]
fn after_joining_both_devices_hold_both_accounts() {
    let mut pair = pair();
    assert_eq!(pair.first.names(), ["a", "b"]);
    assert_eq!(pair.second.names(), ["a", "b"]);
}

#[test]
fn joining_keeps_the_device_password_and_the_settings_survive_a_lock() {
    let mut pair = pair();
    pair.second.session.lock();
    pair.second.session.unlock(&pair.second.password).unwrap();
    assert_eq!(pair.second.session.sync_statuses().unwrap().len(), 1);
    assert!(!pair.second.sync(&mut pair.cloud).0);
}

#[test]
fn joining_needs_the_right_password_and_secret_and_changes_nothing_otherwise() {
    let clock = FakeClock::new();
    let (mut first, mut second) = (device(1, &clock), device(2, &clock));
    let (cloud, secret) = first.turn_on(HERE);
    let before = second.storage.bytes();
    for (password, secret) in [
        ("not the sync passphrase", secret),
        (SYNC_PASSWORD, SyncSecret::from_bytes([1; 16])),
    ] {
        let refused = second
            .session
            .prepare_join(&cloud, secret, password, at(HERE));
        let expected = SyncError::File(SyncFileError::UnwrapFailed);
        assert_eq!(refused.unwrap_err(), expected);
    }
    assert_eq!(second.storage.bytes(), before);
}

#[test]
fn identical_accounts_are_not_doubled_on_joining_and_the_preview_says_so() {
    let clock = FakeClock::new();
    let (mut first, mut second) = (device(1, &clock), device(2, &clock));
    first.add("same");
    first.add("only-first");
    let (mut cloud, secret) = first.turn_on(HERE);
    second.add("same");
    second.add("only-second");
    let pending = second
        .session
        .prepare_join(&cloud, secret, SYNC_PASSWORD, at(HERE))
        .unwrap();
    let expected = JoinPreview {
        added: 1,
        duplicates: 1,
        removed: 0,
    };
    assert_eq!(second.session.preview_join(&pending), Ok(expected));
    let step = second.session.commit_join(pending).unwrap();
    second.write(&mut cloud, step.upload);
    assert_eq!(second.names(), ["only-first", "only-second", "same"]);
    first.sync(&mut cloud);
    assert_eq!(first.names(), second.names());
}

#[test]
fn one_account_in_the_file_replaces_only_one_of_two_identical_local_ones() {
    let clock = FakeClock::new();
    let (mut first, mut second) = (device(1, &clock), device(2, &clock));
    first.add("same");
    let (mut cloud, secret) = first.turn_on(HERE);
    second.add("same");
    second.add("same");
    second.join(&mut cloud, &secret);
    assert_eq!(second.names(), ["same", "same"]);
}

#[test]
fn edits_and_deletions_travel() {
    let mut pair = pair();
    pair.clock.advance_secs(1);
    let a = pair.first.id_of("a");
    let rename = EntryChanges {
        account: Some("a renamed".into()),
        ..EntryChanges::default()
    };
    pair.first
        .session
        .edit_entry(a, rename, &OtpRegistry::with_builtins())
        .unwrap();
    let b = pair.first.id_of("b");
    pair.first.session.delete_entry(b).unwrap();
    pair.first.sync(&mut pair.cloud);
    let (wrote, step) = pair.second.sync(&mut pair.cloud);
    assert!(step.local_changed && !wrote);
    assert_eq!(pair.second.names(), ["a renamed"]);
}

#[test]
fn a_round_with_nothing_new_writes_neither_the_file_nor_the_vault() {
    let mut pair = pair();
    pair.first.sync(&mut pair.cloud);
    let before = pair.first.storage.bytes();
    let step = pair.first.session.sync_only(&pair.cloud).unwrap();
    let nothing = SyncStep {
        upload: None,
        local_changed: false,
        older_than_seen: false,
        old_password_returned: false,
    };
    assert_eq!(step, nothing);
    assert_eq!(pair.first.storage.bytes(), before);
}

#[test]
fn a_change_lost_to_another_devices_upload_comes_back() {
    let mut pair = pair();
    pair.clock.advance_secs(1);
    pair.first.add("from-first");
    pair.second.add("from-second");
    // Both read the same version, so the second write replaces the first.
    let read = pair.cloud.clone();
    let first_step = pair.first.session.sync_only(&read).unwrap();
    let second_step = pair.second.session.sync_only(&read).unwrap();
    pair.first.write(&mut pair.cloud, first_step.upload);
    pair.second.write(&mut pair.cloud, second_step.upload);
    pair.first.sync(&mut pair.cloud);
    pair.second.sync(&mut pair.cloud);
    assert_eq!(pair.first.names(), ["a", "b", "from-first", "from-second"]);
    assert_eq!(pair.second.names(), pair.first.names());
}

#[test]
fn an_older_copy_is_flagged_and_receives_the_newer_state() {
    let mut pair = pair();
    let mut restored = pair.cloud.clone();
    pair.clock.advance_secs(1);
    pair.first.add("newer");
    pair.first.sync(&mut pair.cloud);
    let (wrote, step) = pair.first.sync(&mut restored);
    assert!(wrote && step.older_than_seen && !step.local_changed);
    assert_eq!(pair.first.entries_in(&restored), 3);
}

#[test]
fn an_upload_that_was_never_written_is_offered_again() {
    let mut pair = pair();
    pair.clock.advance_secs(1);
    pair.first.add("waiting");
    let lost = pair
        .first
        .session
        .sync_only(&pair.cloud)
        .unwrap()
        .upload
        .unwrap();
    let again = pair
        .first
        .session
        .sync_only(&pair.cloud)
        .unwrap()
        .upload
        .unwrap();
    assert_eq!(again.revision, lost.revision);
    pair.first.sync(&mut pair.cloud);
    assert_eq!(
        pair.first.session.sync_only(&pair.cloud).unwrap().upload,
        None
    );
}

#[test]
fn a_damaged_file_changes_nothing() {
    let mut pair = pair();
    let last = pair.cloud.len() - 1;
    pair.cloud[last] ^= 1;
    let before = pair.first.storage.bytes();
    let result = pair.first.session.sync_only(&pair.cloud);
    assert_eq!(result, Err(SyncError::File(SyncFileError::Damaged)));
    assert_eq!(pair.first.storage.bytes(), before);
}

#[test]
fn a_replacement_file_repairs_sync_for_the_other_devices() {
    let mut pair = pair();
    pair.clock.advance_secs(1);
    pair.first.add("kept");
    pair.cloud.truncate(40);
    let repaired = pair.first.repair(Some(&pair.cloud)).unwrap();
    pair.first.write(&mut pair.cloud, Some(repaired));
    let opened = open_with_password("another long passphrase", &pair.secret, &pair.cloud);
    assert!(opened.is_ok());
    pair.second.sync(&mut pair.cloud);
    assert_eq!(pair.second.names(), ["a", "b", "kept"]);
}

#[test]
fn after_a_password_change_other_devices_carry_on_and_keep_the_new_lock() {
    let mut pair = pair();
    let new_password = "the new long passphrase";
    let step = pair
        .first
        .session
        .change_sync_password_only(&pair.first.password, &pair.cloud, new_password, kdf())
        .unwrap();
    pair.first.write(&mut pair.cloud, step.upload);
    assert!(open_with_password(SYNC_PASSWORD, &pair.secret, &pair.cloud).is_err());
    pair.clock.advance_secs(1);
    pair.second.add("after-the-change");
    pair.second.sync(&mut pair.cloud);
    assert!(open_with_password(new_password, &pair.secret, &pair.cloud).is_ok());
    pair.first.sync(&mut pair.cloud);
    assert_eq!(pair.first.names(), ["a", "after-the-change", "b"]);
}

#[test]
fn a_new_master_key_needs_a_new_place() {
    let mut pair = pair();
    let same = pair.first.session.prepare_new_master_key_only(
        &pair.first.password,
        SYNC_PASSWORD,
        at(HERE),
        kdf(),
    );
    assert_eq!(same.unwrap_err(), SyncError::SameLocation);
}

#[test]
fn joining_the_same_sync_twice_is_refused() {
    let mut pair = pair();
    let again =
        pair.first
            .session
            .prepare_join(&pair.cloud, pair.secret.clone(), SYNC_PASSWORD, at(HERE));
    assert_eq!(again.unwrap_err(), SyncError::AlreadyEnabled);
}

#[test]
fn a_new_master_key_needs_sync_to_be_on() {
    let mut first = device(1, &FakeClock::new());
    let refused =
        first
            .session
            .prepare_new_master_key_only(&first.password, SYNC_PASSWORD, at(HERE), kdf());
    assert_eq!(refused.unwrap_err(), SyncError::NotEnabled);
}

#[test]
fn after_a_new_master_key_other_devices_must_join_again() {
    let mut pair = pair();
    let (mut new_cloud, new_secret) = pair.first.new_master_key("cloud/second.mfasync");
    assert_ne!(pair.secret, new_secret);
    let refused = pair.second.session.sync_only(&new_cloud);
    assert_eq!(refused, Err(SyncError::File(SyncFileError::OtherMasterKey)));
    pair.second.join(&mut new_cloud, &new_secret);
    assert_eq!(pair.second.names(), ["a", "b"]);
}

#[test]
fn turning_sync_off_keeps_the_accounts_and_forgets_the_keys() {
    let mut pair = pair();
    let password = pair.first.password.clone();
    pair.first.session.disable_only(&password).unwrap();
    assert_eq!(pair.first.session.sync_statuses(), Ok(vec![]));
    let after = pair.first.session.sync_only(&pair.cloud);
    assert_eq!(after, Err(SyncError::NotEnabled));
    assert_eq!(
        pair.first.session.disable_only(&password),
        Err(SyncError::NotEnabled)
    );
    assert_eq!(pair.first.names(), ["a", "b"]);
}

#[test]
fn the_sync_secret_is_shown_only_for_the_device_password() {
    let mut pair = pair();
    let wrong = pair.first.session.reveal_only(SYNC_PASSWORD);
    let expected = SyncError::Session(SessionError::Vault(VaultError::UnwrapFailed));
    assert_eq!(wrong, Err(expected));
    let password = pair.first.password.clone();
    assert_eq!(pair.first.session.reveal_only(&password), Ok(pair.secret));
}

#[test]
fn changing_anything_about_sync_needs_the_device_password() {
    let mut pair = pair();
    let before = pair.first.storage.bytes();
    let session = &mut pair.first.session;
    // The sync password is not the device password.
    let wrong = SYNC_PASSWORD;
    let refused = [
        session
            .change_sync_password_only(wrong, &pair.cloud, "the new long passphrase", kdf())
            .unwrap_err(),
        session
            .prepare_new_master_key_only(wrong, SYNC_PASSWORD, at("cloud/second.mfasync"), kdf())
            .unwrap_err(),
        session
            .replacement_sync_file_only(wrong, SYNC_PASSWORD, None, kdf())
            .unwrap_err(),
        session.disable_only(wrong).unwrap_err(),
    ];
    let expected = SyncError::Session(SessionError::Vault(VaultError::UnwrapFailed));
    for error in refused {
        assert_eq!(error, expected);
    }
    assert_eq!(pair.first.storage.bytes(), before);
}

#[test]
fn sync_carries_on_after_the_device_password_and_with_it_the_vault_key_changed() {
    let mut pair = pair();
    pair.first
        .session
        .change_password(&pair.first.password, "a new device password", kdf())
        .unwrap();
    pair.first.session.lock();
    pair.first.session.unlock("a new device password").unwrap();

    pair.second.add("added elsewhere");
    pair.second.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);

    assert!(pair.first.names().contains(&"added elsewhere".to_owned()));
}

#[test]
fn a_missing_file_can_be_replaced() {
    let mut pair = pair();
    assert!(pair.first.repair(None).is_ok());
}

#[test]
fn a_file_that_still_opens_is_not_replaced() {
    let mut pair = pair();
    let cloud = pair.cloud.clone();
    let refused = pair.first.repair(Some(&cloud));
    assert_eq!(refused, Err(SyncError::NothingToRepair));
}

#[test]
fn a_file_with_another_master_key_is_not_replaced() {
    let mut pair = pair();
    let (new_cloud, _) = pair.first.new_master_key("cloud/second.mfasync");
    let refused = pair.second.repair(Some(&new_cloud));
    assert_eq!(refused, Err(SyncError::File(SyncFileError::OtherMasterKey)));
}

#[test]
fn a_file_from_a_newer_version_is_not_replaced() {
    let mut pair = pair();
    // The low byte of the format version.
    pair.cloud[9] += 1;
    let refused = pair.first.repair(Some(&pair.cloud));
    assert_eq!(refused, Err(SyncError::File(SyncFileError::Unsupported)));
}

#[test]
fn a_locked_vault_refuses_to_sync() {
    let mut pair = pair();
    pair.first.session.lock();
    let result = pair.first.session.sync_only(&pair.cloud);
    assert_eq!(result, Err(SyncError::Session(SessionError::Locked)));
}

#[test]
fn syncing_in_the_background_does_not_delay_the_idle_lock() {
    let mut pair = pair();
    pair.first.session.record_activity();
    pair.clock.advance_secs(200);
    pair.first.session.sync_only(&pair.cloud).unwrap();
    pair.clock.advance_secs(101);
    assert!(!pair.first.session.is_unlocked());
}

#[test]
fn if_the_vault_cannot_be_saved_nothing_is_offered_for_upload() {
    let mut pair = pair();
    pair.clock.advance_secs(1);
    pair.second.add("incoming");
    pair.first.add("outgoing");
    pair.second.sync(&mut pair.cloud);
    pair.first.storage.set_failing(true);
    let result = pair.first.session.sync_only(&pair.cloud);
    assert!(matches!(
        result,
        Err(SyncError::Session(SessionError::Storage(_)))
    ));
    pair.first.storage.set_failing(false);
    // The merge stayed in memory; the next round saves it and writes the file.
    assert!(pair
        .first
        .session
        .sync_only(&pair.cloud)
        .unwrap()
        .upload
        .is_some());
}

const CHANGED_PASSWORD: &str = "the changed sync passphrase";

impl Device {
    /// A password change that reaches the file.
    fn change_password(&mut self, cloud: &mut Vec<u8>, new_password: &str) {
        let step = self
            .session
            .change_sync_password_only(&self.password, cloud, new_password, kdf())
            .unwrap();
        self.write(cloud, step.upload);
    }

    fn sees_old_password(&mut self, file: &[u8]) -> bool {
        self.session.sync_only(file).unwrap().old_password_returned
    }
}

#[test]
fn an_old_password_lock_that_returns_after_a_change_is_reported() {
    let mut pair = pair();
    let before = pair.cloud.clone();
    pair.first
        .change_password(&mut pair.cloud, CHANGED_PASSWORD);

    assert!(pair.first.sees_old_password(&before));
    assert!(pair.first.sees_old_password(&before));
}

#[test]
fn once_the_new_lock_has_been_seen_an_old_copy_is_no_longer_reported() {
    let mut pair = pair();
    let before = pair.cloud.clone();
    pair.first
        .change_password(&mut pair.cloud, CHANGED_PASSWORD);

    assert!(!pair.first.sees_old_password(&pair.cloud.clone()));
    assert!(!pair.first.sees_old_password(&before));
}

#[test]
fn a_password_change_that_was_never_written_is_not_watched_for() {
    let mut pair = pair();
    pair.first
        .session
        .change_sync_password_only(&pair.first.password, &pair.cloud, CHANGED_PASSWORD, kdf())
        .unwrap();

    assert!(!pair.first.sees_old_password(&pair.cloud.clone()));
}

#[test]
fn the_watch_for_an_old_lock_survives_a_restart() {
    let mut pair = pair();
    let before = pair.cloud.clone();
    pair.first
        .change_password(&mut pair.cloud, CHANGED_PASSWORD);

    pair.first.session.lock();
    pair.first.session.unlock(&pair.first.password).unwrap();

    assert!(pair.first.sees_old_password(&before));
}

#[test]
fn changing_again_while_an_old_lock_is_back_watches_for_both_earlier_locks() {
    let mut pair = pair();
    let original = pair.cloud.clone();
    pair.first
        .change_password(&mut pair.cloud, CHANGED_PASSWORD);
    let between = pair.cloud.clone();
    pair.cloud.clone_from(&original);
    pair.first
        .change_password(&mut pair.cloud, "yet another sync passphrase");

    assert!(pair.first.sees_old_password(&original));
    assert!(pair.first.sees_old_password(&between));
}

#[test]
fn a_later_change_by_another_device_is_not_an_old_password() {
    let mut pair = pair();
    let before = pair.cloud.clone();
    pair.first
        .change_password(&mut pair.cloud, CHANGED_PASSWORD);
    pair.second
        .change_password(&mut pair.cloud, "the other device's passphrase");

    assert!(!pair.first.sees_old_password(&pair.cloud.clone()));
    assert!(!pair.first.sees_old_password(&before));
}

#[test]
fn moving_points_the_device_at_the_new_place_and_keeps_the_keys() {
    let mut pair = pair();
    let pending = pair
        .first
        .session
        .prepare_move_only(&pair.first.password, at(THERE))
        .unwrap();
    assert_eq!(pair.first.session.provider_only(), Ok(at(HERE)));

    pair.first
        .session
        .commit_move(pending, &pair.cloud)
        .unwrap();

    assert_eq!(pair.first.session.provider_only(), Ok(at(THERE)));
    pair.first.add("after the move");
    pair.first.sync(&mut pair.cloud);
    pair.second.sync(&mut pair.cloud);
    assert!(pair.second.names().contains(&"after the move".to_owned()));
}

#[test]
fn moving_asks_for_the_device_password() {
    let mut pair = pair();
    let refused = pair.first.session.prepare_move_only("not it", at(THERE));
    assert_eq!(
        refused.unwrap_err(),
        SyncError::Session(SessionError::Vault(VaultError::UnwrapFailed))
    );
}

#[test]
fn moving_to_where_the_file_already_is_is_refused() {
    let mut pair = pair();
    let refused = pair
        .first
        .session
        .prepare_move_only(&pair.first.password, at(HERE));
    assert_eq!(refused.unwrap_err(), SyncError::AlreadyThere);
}

#[test]
fn the_device_stays_unless_the_file_there_opens_with_its_keys() {
    let mut pair = pair();
    let mut stranger = device(9, &pair.clock);
    let (foreign, _) = stranger.turn_on(THERE);
    for unusable in [foreign.as_slice(), b"not a sync file"] {
        let pending = pair
            .first
            .session
            .prepare_move_only(&pair.first.password, at(THERE))
            .unwrap();
        assert!(matches!(
            pair.first.session.commit_move(pending, unusable),
            Err(SyncError::File(_))
        ));
        assert_eq!(pair.first.session.provider_only(), Ok(at(HERE)));
    }
}

#[path = "sync_targets_tests.rs"]
mod several_targets;

#[test]
fn another_devices_write_is_seen_without_merging_anything() {
    let mut pair = pair();
    let target = pair.first.session.only();
    let unchanged = |pair: &mut Pair| {
        pair.first
            .session
            .has_unmerged_changes(target, &pair.cloud)
            .unwrap()
    };
    assert!(!unchanged(&mut pair));

    pair.clock.advance_secs(1);
    pair.second.add("from the other device");
    pair.second.sync(&mut pair.cloud);
    let stored_before = pair.first.storage.bytes();

    assert!(unchanged(&mut pair));
    assert_eq!(pair.first.storage.bytes(), stored_before);
    assert_eq!(pair.first.entries_in(&pair.cloud), 3);
    assert!(unchanged(&mut pair), "looking again changes nothing");

    pair.first.sync(&mut pair.cloud);
    assert!(!unchanged(&mut pair));
}

#[test]
fn folders_merged_on_one_device_are_merged_on_the_other_after_a_sync() {
    let mut pair = pair();
    let folder = |name: &str| crate::vault::NewFolder {
        name: name.into(),
        color: "blue".into(),
        icon: "briefcase".into(),
        parent: None,
    };
    let theirs = pair.first.session.add_folder(folder("Work")).unwrap();
    let a = pair.first.id_of("a");
    pair.first
        .session
        .put_entry_in_folder(a, Some(theirs))
        .unwrap();
    let mine = pair.second.session.add_folder(folder("Work")).unwrap();
    let b = pair.second.id_of("b");
    pair.second
        .session
        .put_entry_in_folder(b, Some(mine))
        .unwrap();
    pair.first.sync(&mut pair.cloud);
    pair.second.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);
    assert_eq!(pair.first.session.data().unwrap().folders.len(), 2);

    pair.clock.advance_secs(1);
    pair.second
        .session
        .merge_folders(mine, theirs, &[])
        .unwrap();
    pair.second.sync(&mut pair.cloud);
    pair.first.sync(&mut pair.cloud);

    let data = pair.first.session.data().unwrap();
    assert_eq!(data.folders.len(), 1);
    assert_eq!(data.folders[0].id, theirs);
    assert!(data.entries.iter().all(|e| e.folder == Some(theirs)));
}
