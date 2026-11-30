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

    assert_eq!(
        code(first.service.sync_reveal_secret("not it")),
        IpcErrorCode::WrongPassword
    );
    assert_eq!(
        first
            .service
            .sync_reveal_secret(PASSWORD)
            .unwrap()
            .sync_secret_text,
        secret
    );
    assert_eq!(
        code(first.service.sync_turn_off("not it")),
        IpcErrorCode::WrongPassword
    );
    first.service.sync_turn_off(PASSWORD).unwrap();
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
