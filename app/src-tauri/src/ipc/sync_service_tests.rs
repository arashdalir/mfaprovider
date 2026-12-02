use std::fs;
use std::path::{Path, PathBuf};

use mfa_core::vault::{KdfParams, MemoryStorage};
use tempfile::TempDir;

use super::error::IpcErrorCode;
use super::service::test_support::{PASSWORD, TestClock, TestService, totp_request, unlocked};

const SYNC_PASSWORD: &str = "violet harbor cactus ledger";

struct Device {
    service: TestService,
    clock: TestClock,
    _vault: MemoryStorage,
}

fn device() -> Device {
    let (service, vault, clock) = unlocked();
    Device {
        service,
        clock,
        _vault: vault,
    }
}

fn cloud() -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("vault.mfasync");
    (folder, path)
}

/// Turns sync on at `path` and returns the secret as text.
fn turn_on(device: &mut Device, path: &Path) -> String {
    device.service.sync_file_chosen(path.to_path_buf()).unwrap();
    let shown = device
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    device.service.sync_finish_turn_on().unwrap();
    shown.sync_secret_text
}

fn join(device: &mut Device, path: &Path, secret: &str) {
    device.service.sync_file_chosen(path.to_path_buf()).unwrap();
    device
        .service
        .sync_preview_join(secret, SYNC_PASSWORD)
        .unwrap();
    device.service.sync_finish_join().unwrap();
}

/// The first target's id, as the page names it.
fn first_target(device: &mut Device) -> String {
    device.service.sync_status().unwrap().targets[0].id.clone()
}

fn code<T: std::fmt::Debug>(result: Result<T, super::error::IpcError>) -> IpcErrorCode {
    result.unwrap_err().code
}

#[test]
fn an_account_travels_from_one_device_to_the_other() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);
    join(&mut second, &path, &secret);

    first.service.add_entry(totp_request("new")).unwrap();
    assert!(first.service.sync_now().unwrap().wrote);
    assert!(second.service.sync_now().unwrap().local_changed);

    assert_eq!(second.service.list_entries().unwrap().len(), 1);
    let status = second.service.sync_status().unwrap();
    assert!(status.enabled);
    assert_eq!(status.location, Some(path.display().to_string()));
}

#[test]
fn nothing_is_written_or_turned_on_until_the_secret_has_been_shown_and_confirmed() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();

    let shown = first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();

    assert!(shown.qr_svg.unwrap().contains("<svg"));
    assert!(!path.exists());
    assert!(!first.service.sync_status().unwrap().enabled);
}

#[test]
fn turning_sync_on_never_overwrites_a_file() {
    let (_folder, path) = cloud();
    fs::write(&path, b"somebody's file").unwrap();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();

    let refused = first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM);

    assert_eq!(code(refused), IpcErrorCode::SyncFileExists);
    assert_eq!(fs::read(&path).unwrap(), b"somebody's file");
}

#[test]
fn a_file_that_appears_before_confirming_is_not_overwritten_either() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();
    first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    fs::write(&path, b"appeared meanwhile").unwrap();

    assert_eq!(
        code(first.service.sync_finish_turn_on()),
        IpcErrorCode::SyncFileExists
    );
    assert_eq!(fs::read(&path).unwrap(), b"appeared meanwhile");
    assert!(!first.service.sync_status().unwrap().enabled);
}

#[test]
fn nothing_can_be_set_up_before_a_file_is_chosen() {
    let mut first = device();
    let refused = first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM);
    assert_eq!(code(refused), IpcErrorCode::InvalidInput);
}

#[test]
fn a_weak_sync_password_is_refused() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path).unwrap();
    let refused = first
        .service
        .sync_begin_turn_on("passwordpassword", KdfParams::MINIMUM);
    assert_eq!(code(refused), IpcErrorCode::WeakPassword);
}

#[test]
fn joining_previews_first_and_changes_nothing_until_confirmed() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    first.service.add_entry(totp_request("theirs")).unwrap();
    let secret = turn_on(&mut first, &path);
    second.service.sync_file_chosen(path.clone()).unwrap();

    let preview = second
        .service
        .sync_preview_join(&secret, SYNC_PASSWORD)
        .unwrap();

    assert_eq!(preview.added, 1);
    assert!(second.service.list_entries().unwrap().is_empty());
    assert!(!second.service.sync_status().unwrap().enabled);
}

#[test]
fn joining_says_what_is_wrong() {
    let (_folder, path) = cloud();
    let (mut first, mut second) = (device(), device());
    let secret = turn_on(&mut first, &path);

    second.service.sync_file_chosen(path.clone()).unwrap();
    assert_eq!(
        code(
            second
                .service
                .sync_preview_join(&secret, "not the sync password")
        ),
        IpcErrorCode::SyncCannotOpen
    );
    assert_eq!(
        code(second.service.sync_preview_join("mistyped", SYNC_PASSWORD)),
        IpcErrorCode::InvalidInput
    );
    fs::write(&path, b"not a sync file").unwrap();
    assert_eq!(
        code(second.service.sync_preview_join(&secret, SYNC_PASSWORD)),
        IpcErrorCode::SyncFileDamaged
    );
    fs::remove_file(&path).unwrap();
    assert_eq!(
        code(second.service.sync_preview_join(&secret, SYNC_PASSWORD)),
        IpcErrorCode::SyncFileMissing
    );
}

#[test]
fn a_missing_file_is_reported_and_not_recreated() {
    let (_folder, path) = cloud();
    let mut first = device();
    turn_on(&mut first, &path);
    fs::remove_file(&path).unwrap();

    assert_eq!(
        code(first.service.sync_now()),
        IpcErrorCode::SyncFileMissing
    );
    assert!(!path.exists());
}

#[test]
fn the_secret_and_turning_off_need_the_device_password() {
    let (_folder, path) = cloud();
    let mut first = device();
    let secret = turn_on(&mut first, &path);
    let target = first_target(&mut first);

    assert_eq!(
        code(first.service.sync_reveal_secret(&target, "not it")),
        IpcErrorCode::WrongPassword
    );
    assert_eq!(
        first
            .service
            .sync_reveal_secret(&target, PASSWORD)
            .unwrap()
            .sync_secret_text,
        secret
    );
    assert_eq!(
        code(first.service.sync_turn_off(&target, "not it", true)),
        IpcErrorCode::WrongPassword
    );
    first
        .service
        .sync_turn_off(&target, PASSWORD, true)
        .unwrap();
    assert!(!first.service.sync_status().unwrap().enabled);
    assert!(path.exists());
}

#[test]
fn locking_by_any_route_drops_what_was_pending_and_the_chosen_file() {
    let routes: [fn(&mut Device); 2] = [
        |device| device.service.lock(),
        |device| {
            device.clock.advance_secs(3600);
            device.service.tick();
        },
    ];
    for lock in routes {
        let (_folder, path) = cloud();
        let mut first = device();
        first.service.sync_file_chosen(path.clone()).unwrap();
        first
            .service
            .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
            .unwrap();

        lock(&mut first);
        assert_eq!(code(first.service.sync_status()), IpcErrorCode::Locked);
        first.service.unlock(PASSWORD).unwrap();

        assert_eq!(
            code(first.service.sync_finish_turn_on()),
            IpcErrorCode::InvalidInput
        );
        assert_eq!(
            code(
                first
                    .service
                    .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
            ),
            IpcErrorCode::InvalidInput
        );
        assert!(!path.exists());
    }
}

#[test]
fn a_file_cannot_be_chosen_while_locked_and_cancelling_drops_what_was_pending() {
    let (_folder, path) = cloud();
    let mut first = device();
    first.service.sync_file_chosen(path.clone()).unwrap();
    first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    first.service.sync_cancel();
    assert_eq!(
        code(first.service.sync_finish_turn_on()),
        IpcErrorCode::InvalidInput
    );
    first.service.lock();
    assert_eq!(
        code(first.service.sync_file_chosen(path)),
        IpcErrorCode::Locked
    );
}

/// The phone's documents, shared by two devices like a cloud folder. A document that the
/// system's "create" dialog has just made is empty.
#[derive(Clone, Default)]
struct SharedDocuments(
    std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
);

impl super::sync_file::DocumentAccess for SharedDocuments {
    fn read(&self, uri: &str, limit: usize) -> Result<Option<Vec<u8>>, mfa_sync::ProviderError> {
        let files = self.0.lock().unwrap();
        Ok(files
            .get(uri)
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| bytes.iter().copied().take(limit + 1).collect()))
    }

    fn write(&self, uri: &str, bytes: &[u8]) -> Result<(), mfa_sync::ProviderError> {
        self.0
            .lock()
            .unwrap()
            .insert(uri.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn an_account_travels_between_two_devices_through_a_document() {
    let documents = SharedDocuments::default();
    let uri = "content://cloud/mfa-provider.mfasync".to_owned();
    documents.0.lock().unwrap().insert(uri.clone(), Vec::new());
    let (mut first, mut second) = (device(), device());
    first.service = first.service.with_documents(Box::new(documents.clone()));
    second.service = second.service.with_documents(Box::new(documents.clone()));

    first
        .service
        .sync_file_chosen(super::sync_file::SyncFile::Document(uri.clone()))
        .unwrap();
    let shown = first
        .service
        .sync_begin_turn_on(SYNC_PASSWORD, KdfParams::MINIMUM)
        .unwrap();
    first.service.sync_finish_turn_on().unwrap();
    second
        .service
        .sync_file_chosen(super::sync_file::SyncFile::Document(uri))
        .unwrap();
    second
        .service
        .sync_preview_join(&shown.sync_secret_text, SYNC_PASSWORD)
        .unwrap();
    second.service.sync_finish_join().unwrap();

    first.service.add_entry(totp_request("new")).unwrap();
    assert!(first.service.sync_now().unwrap().wrote);
    assert!(second.service.sync_now().unwrap().local_changed);

    assert_eq!(second.service.list_entries().unwrap().len(), 1);
    assert!(
        !second
            .service
            .sync_status()
            .unwrap()
            .location
            .unwrap()
            .contains("content:")
    );
}

fn folder_request(name: &str) -> super::folder_service::NewFolderRequest {
    super::folder_service::NewFolderRequest {
        name: name.into(),
        color: "blue".into(),
        icon: "briefcase".into(),
    }
}

/// A device with a private target and a work target, and the folder of its work accounts.
struct TwoTargets {
    device: Device,
    private: String,
    work: String,
    private_path: PathBuf,
    work_path: PathBuf,
    _folders: (TempDir, TempDir),
}

fn two_targets() -> TwoTargets {
    let ((private_folder, private_path), (work_folder, work_path)) = (cloud(), cloud());
    let mut device = device();
    turn_on(&mut device, &private_path);
    turn_on(&mut device, &work_path);
    let status = device.service.sync_status().unwrap();
    TwoTargets {
        private: status.targets[0].id.clone(),
        work: status.targets[1].id.clone(),
        device,
        private_path,
        work_path,
        _folders: (private_folder, work_folder),
    }
}

#[test]
fn several_targets_are_listed_with_the_first_as_the_default() {
    let mut two = two_targets();
    let status = two.device.service.sync_status().unwrap();
    assert!(status.enabled);
    assert_eq!(status.targets.len(), 2);
    assert!(status.targets[0].is_default && !status.targets[1].is_default);
    assert_eq!(
        status.targets[1].location,
        two.work_path.display().to_string()
    );
    assert_eq!(
        status.location,
        Some(two.private_path.display().to_string())
    );
    two.device
        .service
        .sync_rename(&two.work, "Employer")
        .unwrap();
    assert_eq!(
        two.device.service.sync_status().unwrap().targets[1].name,
        "Employer"
    );
}

#[test]
fn a_folder_is_kept_in_the_target_it_is_placed_in_and_shows_it() {
    let mut two = two_targets();
    let folder = two
        .device
        .service
        .add_folder(folder_request("Work"))
        .unwrap();
    let shown = |device: &mut Device| {
        device.service.list_folders().unwrap()[0]
            .sync_target
            .clone()
    };
    assert_eq!(shown(&mut two.device), Some(two.private.clone()));

    two.device
        .service
        .place_folder(&folder, Some(&two.work))
        .unwrap();
    assert_eq!(shown(&mut two.device), Some(two.work.clone()));
    let moved = two.device.service.list_folders().unwrap()[0].id.clone();
    two.device.service.place_folder(&moved, None).unwrap();
    assert_eq!(shown(&mut two.device), None);
}

#[test]
fn a_target_that_cannot_be_reached_does_not_stop_the_others() {
    let mut two = two_targets();
    two.device.service.add_entry(totp_request("loose")).unwrap();
    fs::remove_file(&two.work_path).unwrap();

    let round = two.device.service.sync_now().unwrap();

    assert!(round.wrote);
    assert_eq!(round.failed.len(), 1);
    assert_eq!(round.failed[0].target, two.work);
    assert_eq!(round.failed[0].code, IpcErrorCode::SyncFileMissing);
    assert!(fs::metadata(&two.private_path).unwrap().len() > 0);
}

#[test]
fn when_every_target_fails_the_first_error_is_returned() {
    let mut two = two_targets();
    fs::remove_file(&two.work_path).unwrap();
    fs::remove_file(&two.private_path).unwrap();
    assert_eq!(
        code(two.device.service.sync_now()),
        IpcErrorCode::SyncFileMissing
    );
}

#[test]
fn syncing_with_no_target_says_sync_is_not_set_up() {
    let mut first = device();
    assert_eq!(code(first.service.sync_now()), IpcErrorCode::SyncNotSetUp);
}

#[test]
fn turning_a_target_off_keeps_or_removes_its_accounts_as_asked() {
    for keep in [true, false] {
        let mut two = two_targets();
        let folder = two
            .device
            .service
            .add_folder(folder_request("Work"))
            .unwrap();
        two.device
            .service
            .place_folder(&folder, Some(&two.work))
            .unwrap();
        let in_work = two.device.service.list_folders().unwrap()[0].id.clone();
        two.device
            .service
            .add_entry(totp_request("inside"))
            .unwrap();
        let entry = two.device.service.list_entries().unwrap()[0].id.clone();
        two.device
            .service
            .put_entry_in_folder(&entry, Some(&in_work))
            .unwrap();
        two.device
            .service
            .sync_turn_off(&two.work, PASSWORD, keep)
            .unwrap();
        let remaining = two.device.service.list_entries().unwrap().len();
        assert_eq!(remaining, usize::from(keep));
        assert_eq!(two.device.service.sync_status().unwrap().targets.len(), 1);
    }
}

#[test]
fn the_default_can_be_changed() {
    let mut two = two_targets();
    two.device.service.sync_set_default(&two.work).unwrap();
    let status = two.device.service.sync_status().unwrap();
    assert_eq!(status.targets[0].id, two.work);
    assert!(status.targets[0].is_default);
}

#[test]
fn a_made_up_target_is_refused() {
    let mut two = two_targets();
    for bad in [
        "",
        "zz",
        "not hex at all, but thirty-two long!",
        &"0".repeat(32),
    ] {
        assert!(two.device.service.sync_rename(bad, "x").is_err(), "{bad}");
    }
}
