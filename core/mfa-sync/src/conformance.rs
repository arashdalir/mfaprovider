//! What every provider must do, wherever it lives. Each provider's tests call [`check`].
//! How a provider behaves when interrupted or when its reads are old differs, and is
//! tested with each.

use crate::provider::{ProviderError, StorageProvider};

/// Runs every case, each on a new provider with no file.
///
/// # Panics
/// When a promise is broken; this is for tests.
pub fn check<P: StorageProvider>(mut empty: impl FnMut() -> P) {
    no_file_reads_as_nothing(empty());
    a_created_file_reads_back_with_its_version(empty());
    creating_never_overwrites(empty());
    replacing_the_current_version_gives_a_new_one(empty());
    replacing_an_outdated_version_is_a_conflict(empty());
    replacing_a_missing_file_is_a_conflict(empty());
}

fn stored(provider: &mut impl StorageProvider) -> Option<Vec<u8>> {
    provider
        .read()
        .expect("reading works")
        .map(|found| found.bytes)
}

fn no_file_reads_as_nothing(mut provider: impl StorageProvider) {
    assert_eq!(stored(&mut provider), None);
}

fn a_created_file_reads_back_with_its_version(mut provider: impl StorageProvider) {
    let version = provider.create(b"first").expect("creating works");
    let found = provider.read().expect("reading works").expect("a file");
    assert_eq!(found.bytes, b"first");
    assert_eq!(found.version, version);
}

fn creating_never_overwrites(mut provider: impl StorageProvider) {
    provider.create(b"first").expect("creating works");
    assert_eq!(provider.create(b"other"), Err(ProviderError::Conflict));
    assert_eq!(stored(&mut provider).as_deref(), Some(&b"first"[..]));
}

fn replacing_the_current_version_gives_a_new_one(mut provider: impl StorageProvider) {
    let first = provider.create(b"first").expect("creating works");
    let second = provider
        .replace(b"second", &first)
        .expect("replacing works");
    let found = provider.read().expect("reading works").expect("a file");
    assert_ne!(first, second);
    assert_eq!(found.bytes, b"second");
    assert_eq!(found.version, second);
}

fn replacing_an_outdated_version_is_a_conflict(mut provider: impl StorageProvider) {
    let first = provider.create(b"first").expect("creating works");
    provider
        .replace(b"second", &first)
        .expect("replacing works");
    assert_eq!(
        provider.replace(b"third", &first),
        Err(ProviderError::Conflict)
    );
    assert_eq!(stored(&mut provider).as_deref(), Some(&b"second"[..]));
}

fn replacing_a_missing_file_is_a_conflict(mut provider: impl StorageProvider) {
    let never_stored = crate::provider::Version::of_content(b"first");
    assert_eq!(
        provider.replace(b"second", &never_stored),
        Err(ProviderError::Conflict)
    );
    assert_eq!(stored(&mut provider), None);
}
