use sha2::{Digest, Sha256};
use thiserror::Error;

/// Names one state of the stored file. Only its own provider gives it a meaning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version(Vec<u8>);

impl Version {
    /// A provider's own marker, such as an `ETag` or a revision.
    #[must_use]
    pub fn new(marker: impl Into<Vec<u8>>) -> Self {
        Self(marker.into())
    }

    /// For storage that has no versions: the SHA-256 of the content.
    #[must_use]
    pub fn of_content(bytes: &[u8]) -> Self {
        Self::new(Sha256::digest(bytes).to_vec())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub bytes: Vec<u8>,
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guarantee {
    Enforced,
    BestEffort,
}

/// What a provider can promise. Nothing may depend on these for correctness (ADR-0019).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guarantees {
    /// No other writer's version is ever replaced unseen.
    pub conditional_write: Guarantee,
    /// An interrupted write leaves the old or the new file, never a mixture.
    pub atomic_write: Guarantee,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum ProviderError {
    #[error("the sync file changed since it was read")]
    Conflict,
    #[error("the file is larger than any sync file")]
    TooLarge,
    #[error("the sync file cannot be reached: {0}")]
    Unavailable(String),
}

/// One sync file in some storage. A read may be old: a cloud app can hand out its cached
/// copy.
pub trait StorageProvider {
    fn guarantees(&self) -> Guarantees;

    /// The file and its version, or `None` if there is no file.
    ///
    /// # Errors
    /// [`ProviderError::Unavailable`] or [`ProviderError::TooLarge`].
    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError>;

    /// Writes over the version `expected` only.
    ///
    /// # Errors
    /// [`ProviderError::Conflict`] if the file is gone or has another version; or as
    /// [`StorageProvider::read`].
    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError>;

    /// Writes only if there is no file.
    ///
    /// # Errors
    /// [`ProviderError::Conflict`] if something is there; or
    /// [`ProviderError::Unavailable`].
    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError>;
}

impl<P: StorageProvider + ?Sized> StorageProvider for Box<P> {
    fn guarantees(&self) -> Guarantees {
        (**self).guarantees()
    }

    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError> {
        (**self).read()
    }

    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError> {
        (**self).replace(bytes, expected)
    }

    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        (**self).create(bytes)
    }
}
