//! The built-in kinds of storage: a path on a computer (from mfa-sync), a document the system's
//! file picker handed out on a phone (ADR-0029). Which one is kept in the vault's provider setting.

use std::path::PathBuf;
use std::sync::Arc;

use mfa_core::vault::{MAX_SYNC_FILE_LENGTH, ProviderConfig};
use mfa_sync::{
    FileKind, Guarantee, Guarantees, ProviderError, ProviderKind, ProviderRegistry, SetupError,
    Snapshot, StorageProvider, Version,
};

use super::error::{IpcError, IpcErrorCode};

const DOCUMENT_PROVIDER: &str = "android-document";
const URI_SETTING: &str = "uri";

/// The phone's way of reaching documents. Only the platform implements it for real.
pub trait DocumentAccess: Send + Sync {
    /// The document's bytes, `None` if it is gone or empty (a document just made by the
    /// system's "create" dialog is empty; a person's "empty" file often holds a blank line). At most `limit` bytes are read; one more than
    /// that tells the caller the document is too large.
    ///
    /// # Errors
    /// [`ProviderError::Unavailable`] if the document cannot be reached.
    fn read(&self, uri: &str, limit: usize) -> Result<Option<Vec<u8>>, ProviderError>;

    /// Replaces the document's whole content.
    ///
    /// # Errors
    /// [`ProviderError::Unavailable`] if the document cannot be written.
    fn write(&self, uri: &str, bytes: &[u8]) -> Result<(), ProviderError>;
}

/// For platforms without documents: nothing can be reached.
pub struct NoDocuments;

impl DocumentAccess for NoDocuments {
    fn read(&self, _uri: &str, _limit: usize) -> Result<Option<Vec<u8>>, ProviderError> {
        Err(ProviderError::Unavailable("no documents here".into()))
    }

    fn write(&self, _uri: &str, _bytes: &[u8]) -> Result<(), ProviderError> {
        Err(ProviderError::Unavailable("no documents here".into()))
    }
}

/// What the file dialog hands out: somewhere to keep the sync file, before it is a provider
/// setting.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncFile {
    Path(PathBuf),
    Document(String),
}

impl From<PathBuf> for SyncFile {
    fn from(path: PathBuf) -> Self {
        Self::Path(path)
    }
}

impl SyncFile {
    /// What the vault stores to find the file again.
    ///
    /// # Errors
    /// If a path cannot be written as text.
    pub fn config(&self) -> Result<ProviderConfig, IpcError> {
        match self {
            Self::Path(path) => Ok(FileKind::config(path)?),
            Self::Document(uri) => Ok(DocumentKind::config(uri)),
        }
    }
}

impl From<SetupError> for IpcError {
    fn from(error: SetupError) -> Self {
        match error {
            SetupError::PathNotText => Self::invalid_input("the file's path cannot be stored"),
            SetupError::UnknownKind(_) | SetupError::MissingSetting(_) => {
                Self::new(IpcErrorCode::Unsupported)
            }
        }
    }
}

/// Every kind of storage this build can reach: files on this device, and on a phone the
/// documents its file picker hands out.
pub fn builtin_registry(documents: Box<dyn DocumentAccess>) -> Arc<ProviderRegistry> {
    let mut registry = ProviderRegistry::new();
    registry.register(FileKind);
    registry.register(DocumentKind { documents });
    Arc::new(registry)
}

/// The phone's documents as a kind of storage (ADR-0029).
pub struct DocumentKind {
    documents: Box<dyn DocumentAccess>,
}

impl DocumentKind {
    fn config(uri: &str) -> ProviderConfig {
        ProviderConfig::new(DOCUMENT_PROVIDER, [(URI_SETTING, uri)])
    }

    fn uri(config: &ProviderConfig) -> Result<&str, SetupError> {
        config
            .setting(URI_SETTING)
            .ok_or(SetupError::MissingSetting(URI_SETTING))
    }
}

impl ProviderKind for DocumentKind {
    fn kind(&self) -> &'static str {
        DOCUMENT_PROVIDER
    }

    fn label(&self) -> &'static str {
        "A file on this phone"
    }

    fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
        Ok(Box::new(DocumentProvider {
            documents: &*self.documents,
            uri: Self::uri(config)?,
        }))
    }

    /// A document's address says nothing a person can use.
    fn location(&self, config: &ProviderConfig) -> Result<String, SetupError> {
        Self::uri(config).map(|_| "the file you chose on this phone".to_owned())
    }
}

/// A sync file that is a document (ADR-0029). The system gives no way to write only over a
/// known version and writes are not atomic, so both promises are best effort. A write is read
/// back: a cloud app may hand out its old copy, and the caller is told so.
pub struct DocumentProvider<'a> {
    documents: &'a dyn DocumentAccess,
    uri: &'a str,
}

impl DocumentProvider<'_> {
    fn read_shared(&self) -> Result<Option<Snapshot>, ProviderError> {
        let Some(bytes) = self.documents.read(self.uri, MAX_SYNC_FILE_LENGTH)? else {
            return Ok(None);
        };
        if is_blank(&bytes) {
            return Ok(None);
        }
        if bytes.len() > MAX_SYNC_FILE_LENGTH {
            return Err(ProviderError::TooLarge);
        }
        let version = Version::of_content(&bytes);
        Ok(Some(Snapshot { bytes, version }))
    }

    fn write_and_check(&self, bytes: &[u8]) -> Result<Version, ProviderError> {
        self.documents.write(self.uri, bytes)?;
        match self.read_shared()? {
            Some(back) if back.bytes == bytes => Ok(back.version),
            _ => Err(ProviderError::Unavailable(
                "the file was written, but reading it back gave something else".into(),
            )),
        }
    }
}

impl StorageProvider for DocumentProvider<'_> {
    fn guarantees(&self) -> Guarantees {
        Guarantees {
            conditional_write: Guarantee::BestEffort,
            atomic_write: Guarantee::BestEffort,
        }
    }

    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError> {
        self.read_shared()
    }

    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError> {
        match self.read_shared()? {
            Some(found) if found.version == *expected => self.write_and_check(bytes),
            _ => Err(ProviderError::Conflict),
        }
    }

    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        if self.read_shared()?.is_some() {
            return Err(ProviderError::Conflict);
        }
        self.write_and_check(bytes)
    }
}

/// Nothing but white space (and a byte order mark): a file somebody made by hand and left "empty".
fn is_blank(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    text.iter().all(u8::is_ascii_whitespace)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    /// A phone's documents in memory. `stale` makes reads return the content before the
    /// last write, like a cloud app that has not caught up.
    #[derive(Default)]
    struct FakeDocuments {
        files: Mutex<HashMap<String, Vec<u8>>>,
        stale: Mutex<Option<Vec<u8>>>,
    }

    impl FakeDocuments {
        fn with(uri: &str, bytes: &[u8]) -> Self {
            let fake = Self::default();
            fake.files
                .lock()
                .unwrap()
                .insert(uri.to_owned(), bytes.to_vec());
            fake
        }
    }

    impl DocumentAccess for FakeDocuments {
        fn read(&self, uri: &str, limit: usize) -> Result<Option<Vec<u8>>, ProviderError> {
            if let Some(old) = self.stale.lock().unwrap().clone() {
                return Ok(Some(old));
            }
            let files = self.files.lock().unwrap();
            Ok(files
                .get(uri)
                .filter(|bytes| !bytes.is_empty())
                .map(|bytes| bytes.iter().copied().take(limit + 1).collect()))
        }

        fn write(&self, uri: &str, bytes: &[u8]) -> Result<(), ProviderError> {
            self.files
                .lock()
                .unwrap()
                .insert(uri.to_owned(), bytes.to_vec());
            Ok(())
        }
    }

    const URI: &str = "content://cloud/mfa-provider.mfasync";

    fn provider<'a>(documents: &'a FakeDocuments) -> DocumentProvider<'a> {
        DocumentProvider {
            documents,
            uri: URI,
        }
    }

    #[test]
    fn an_empty_document_counts_as_no_file_and_can_be_created_in() {
        let documents = FakeDocuments::with(URI, b"");
        let mut provider = provider(&documents);
        assert!(provider.read().unwrap().is_none());
        provider.create(b"first").unwrap();
        assert_eq!(provider.read().unwrap().unwrap().bytes, b"first");
    }

    #[test]
    fn a_file_with_only_blank_space_counts_as_empty() {
        for blank in [&b"\r\n"[..], b" \n", b"\xEF\xBB\xBF\r\n"] {
            let documents = FakeDocuments::with(URI, blank);
            let mut provider = provider(&documents);
            assert!(provider.read().unwrap().is_none());
            provider.create(b"first").unwrap();
        }
    }

    #[test]
    fn a_file_with_anything_else_is_not_empty() {
        let documents = FakeDocuments::with(URI, b"\r\nx");
        assert!(provider(&documents).read().unwrap().is_some());
    }

    #[test]
    fn creating_over_a_file_is_a_conflict() {
        let documents = FakeDocuments::with(URI, b"there");
        assert_eq!(
            provider(&documents).create(b"new").unwrap_err(),
            ProviderError::Conflict
        );
    }

    #[test]
    fn replacing_needs_the_version_that_was_read() {
        let documents = FakeDocuments::with(URI, b"one");
        let mut provider = provider(&documents);
        let seen = provider.read().unwrap().unwrap().version;
        provider.replace(b"two", &seen).unwrap();
        assert_eq!(
            provider.replace(b"three", &seen).unwrap_err(),
            ProviderError::Conflict
        );
    }

    #[test]
    fn a_missing_file_cannot_be_replaced() {
        let documents = FakeDocuments::default();
        assert_eq!(
            provider(&documents)
                .replace(b"x", &Version::of_content(b"y"))
                .unwrap_err(),
            ProviderError::Conflict
        );
    }

    #[test]
    fn a_file_larger_than_any_sync_file_is_refused() {
        let documents = FakeDocuments::with(URI, &vec![1; MAX_SYNC_FILE_LENGTH + 1]);
        assert_eq!(
            provider(&documents).read().unwrap_err(),
            ProviderError::TooLarge
        );
    }

    #[test]
    fn a_write_that_reads_back_as_the_old_copy_is_reported() {
        let documents = FakeDocuments::with(URI, b"one");
        let mut provider = provider(&documents);
        let seen = provider.read().unwrap().unwrap().version;
        *documents.stale.lock().unwrap() = Some(b"one".to_vec());
        assert!(matches!(
            provider.replace(b"two", &seen).unwrap_err(),
            ProviderError::Unavailable(_)
        ));
    }

    fn registry(documents: FakeDocuments) -> Arc<ProviderRegistry> {
        builtin_registry(Box::new(documents))
    }

    #[test]
    fn what_the_vault_stores_finds_the_same_document_again() {
        let documents = FakeDocuments::with(URI, b"there");
        let registry = registry(documents);
        let config = SyncFile::Document(URI.to_owned()).config().unwrap();
        let found = registry.open(&config).unwrap().read().unwrap().unwrap();
        assert_eq!(found.bytes, b"there");
    }

    #[test]
    fn an_unknown_provider_is_unsupported() {
        let registry = registry(FakeDocuments::default());
        let config = ProviderConfig::new("webdav", [("url", "https://x")]);
        let error = IpcError::from(registry.location(&config).unwrap_err());
        assert_eq!(error.code, IpcErrorCode::Unsupported);
    }

    #[test]
    fn a_document_is_never_shown_by_its_address() {
        let registry = registry(FakeDocuments::default());
        let config = SyncFile::Document(URI.to_owned()).config().unwrap();
        assert!(!registry.location(&config).unwrap().contains("content:"));
    }
}
