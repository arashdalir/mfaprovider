//! The same promises, checked against every provider (ADR-0019), plus what each one does
//! when things go wrong.

use std::fs;

use mfa_core::vault::MAX_SYNC_FILE_LENGTH;
use mfa_sync::{
    conformance, FileProvider, Guarantee, MemoryProvider, ProviderError, StorageProvider,
};

#[test]
fn the_file_provider_keeps_the_promises() {
    let mut folders = Vec::new();
    conformance::check(|| {
        let folder = tempfile::tempdir().unwrap();
        let provider = FileProvider::new(folder.path().join("vault.mfasync"));
        folders.push(folder);
        provider
    });
}

#[test]
fn the_in_memory_provider_keeps_the_promises() {
    conformance::check(MemoryProvider::new);
}

#[test]
fn a_file_provider_cannot_promise_that_nobody_writes_in_between() {
    let guarantees = FileProvider::new("anywhere").guarantees();
    assert_eq!(guarantees.conditional_write, Guarantee::BestEffort);
    assert_eq!(guarantees.atomic_write, Guarantee::Enforced);
}

#[test]
fn writing_a_file_leaves_nothing_else_in_the_folder() {
    let folder = tempfile::tempdir().unwrap();
    let mut provider = FileProvider::new(folder.path().join("vault.mfasync"));
    let version = provider.create(b"one").unwrap();
    provider.replace(b"two", &version).unwrap();
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn a_half_written_temporary_file_from_a_crash_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut provider = FileProvider::new(folder.path().join("vault.mfasync"));
    let version = provider.create(b"complete").unwrap();
    fs::write(folder.path().join("vault.mfasync.tmp"), b"half").unwrap();

    let found = provider.read().unwrap().unwrap();
    assert_eq!(
        (found.bytes.as_slice(), &found.version),
        (&b"complete"[..], &version)
    );
    provider.replace(b"next", &version).unwrap();
    assert_eq!(provider.read().unwrap().unwrap().bytes, b"next");
}

#[test]
fn a_folder_that_is_not_there_reads_as_missing_and_cannot_be_written() {
    let folder = tempfile::tempdir().unwrap();
    let mut provider = FileProvider::new(folder.path().join("unplugged").join("vault.mfasync"));
    assert_eq!(provider.read(), Ok(None));
    assert!(matches!(
        provider.create(b"x"),
        Err(ProviderError::Unavailable(_))
    ));
}

#[test]
fn something_that_cannot_be_read_is_unavailable_rather_than_missing() {
    let folder = tempfile::tempdir().unwrap();
    let mut provider = FileProvider::new(folder.path());
    assert!(matches!(
        provider.read(),
        Err(ProviderError::Unavailable(_))
    ));
}

#[test]
fn a_file_larger_than_any_sync_file_is_not_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("vault.mfasync");
    let file = fs::File::create(&path).unwrap();
    file.set_len(u64::try_from(MAX_SYNC_FILE_LENGTH).unwrap() + 1)
        .unwrap();
    assert_eq!(FileProvider::new(path).read(), Err(ProviderError::TooLarge));
}

#[test]
fn the_file_kind_finds_the_same_file_from_what_the_vault_stores() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("vault.mfasync");
    let config = mfa_sync::FileKind::config(&path).unwrap();
    let mut registry = mfa_sync::ProviderRegistry::new();
    registry.register(mfa_sync::FileKind);

    registry.open(&config).unwrap().create(b"one").unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), b"one");
    assert_eq!(registry.location(&config).unwrap(), path.to_str().unwrap());
}

#[test]
fn the_file_kind_needs_a_path() {
    let mut registry = mfa_sync::ProviderRegistry::new();
    registry.register(mfa_sync::FileKind);
    let config = mfa_core::vault::ProviderConfig::new("file", []);
    assert_eq!(
        registry.location(&config).unwrap_err(),
        mfa_sync::SetupError::MissingSetting("path")
    );
}
