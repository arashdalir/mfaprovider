//! Where the sync file is: a path on a computer, a document the system's file picker handed
//! out on a phone (ADR-0029). Which one is kept in the vault's provider setting.

use std::path::PathBuf;

use mfa_core::vault::{MAX_SYNC_FILE_LENGTH, ProviderConfig};
use mfa_sync::{
    FileProvider, Guarantee, Guarantees, ProviderError, Snapshot, StorageProvider, Version,
};

use super::error::{IpcError, IpcErrorCode};

const FILE_PROVIDER: &str = "file";
const PATH_SETTING: &str = "path";
const DOCUMENT_PROVIDER: &str = "android-document";
const URI_SETTING: &str = "uri";

/// The phone's way of reaching documents. Only the platform implements it for real.
pub trait DocumentAccess: Send {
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
            Self::Path(path) => {
                let text = path
                    .to_str()
                    .ok_or_else(|| IpcError::invalid_input("the file's path cannot be stored"))?;
                Ok(ProviderConfig::new(FILE_PROVIDER, [(PATH_SETTING, text)]))
            }
            Self::Document(uri) => Ok(ProviderConfig::new(
                DOCUMENT_PROVIDER,
                [(URI_SETTING, uri.as_str())],
            )),
        }
    }

    /// # Errors
    /// [`IpcErrorCode::Unsupported`] for a provider this build does not know.
    pub fn from_config(config: &ProviderConfig) -> Result<Self, IpcError> {
        let found = match config.kind() {
            FILE_PROVIDER => config
                .setting(PATH_SETTING)
                .map(|path| Self::Path(PathBuf::from(path))),
            DOCUMENT_PROVIDER => config
                .setting(URI_SETTING)
                .map(|uri| Self::Document(uri.to_owned())),
            _ => None,
        };
        found.ok_or_else(|| IpcError::new(IpcErrorCode::Unsupported))
    }

    /// For the screen. A document's address says nothing a person can use.
    #[must_use]
    pub fn shown(&self) -> String {
        match self {
            Self::Path(path) => path.display().to_string(),
            Self::Document(_) => "the file you chose on this phone".to_owned(),
        }
    }

    #[must_use]
    pub fn provider<'a>(&'a self, documents: &'a dyn DocumentAccess) -> AnyProvider<'a> {
        match self {
            Self::Path(path) => AnyProvider::File(FileProvider::new(path)),
            Self::Document(uri) => AnyProvider::Document(DocumentProvider { documents, uri }),
        }
    }
}

pub enum AnyProvider<'a> {
    File(FileProvider),
    Document(DocumentProvider<'a>),
}

impl StorageProvider for AnyProvider<'_> {
    fn guarantees(&self) -> Guarantees {
        match self {
            Self::File(provider) => provider.guarantees(),
            Self::Document(provider) => provider.guarantees(),
        }
    }

    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError> {
        match self {
            Self::File(provider) => provider.read(),
            Self::Document(provider) => provider.read(),
        }
    }

    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError> {
        match self {
            Self::File(provider) => provider.replace(bytes, expected),
            Self::Document(provider) => provider.replace(bytes, expected),
        }
    }

    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        match self {
            Self::File(provider) => provider.create(bytes),
            Self::Document(provider) => provider.create(bytes),
        }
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

    #[test]
    fn what_the_vault_stores_finds_the_same_file_again() {
        for file in [
            SyncFile::Path(PathBuf::from("/cloud/a.mfasync")),
            SyncFile::Document(URI.to_owned()),
        ] {
            let config = file.config().unwrap();
            assert_eq!(SyncFile::from_config(&config).unwrap(), file);
        }
    }

    #[test]
    fn an_unknown_provider_is_unsupported() {
        let config = ProviderConfig::new("webdav", [("url", "https://x")]);
        assert_eq!(
            SyncFile::from_config(&config).unwrap_err().code,
            IpcErrorCode::Unsupported
        );
    }

    #[test]
    fn a_document_is_never_shown_by_its_address() {
        assert!(
            !SyncFile::Document(URI.to_owned())
                .shown()
                .contains("content:")
        );
    }
}
