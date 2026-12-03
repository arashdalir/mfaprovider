use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use mfa_core::vault::{ProviderConfig, Storage, MAX_SYNC_FILE_LENGTH};
use mfa_storage::FileStorage;

use crate::provider::{Guarantee, Guarantees, ProviderError, Snapshot, StorageProvider, Version};
use crate::registry::{ProviderKind, SetupError};

const KIND: &str = "file";
const PATH_SETTING: &str = "path";

/// The built-in kind for [`FileProvider`]: a file on this computer, or on a net-mounted drive.
pub struct FileKind;

impl FileKind {
    /// What the vault stores to find `path` again.
    ///
    /// # Errors
    /// [`SetupError::PathNotText`] if the path cannot be written as text.
    pub fn config(path: &Path) -> Result<ProviderConfig, SetupError> {
        let text = path.to_str().ok_or(SetupError::PathNotText)?;
        Ok(ProviderConfig::new(KIND, [(PATH_SETTING, text)]))
    }

    fn path(config: &ProviderConfig) -> Result<&str, SetupError> {
        config
            .setting(PATH_SETTING)
            .ok_or(SetupError::MissingSetting(PATH_SETTING))
    }
}

impl ProviderKind for FileKind {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn label(&self) -> &'static str {
        "A file on this device"
    }

    fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
        Ok(Box::new(FileProvider::new(Self::path(config)?)))
    }

    fn location(&self, config: &ProviderConfig) -> Result<String, SetupError> {
        Self::path(config).map(str::to_owned)
    }
}

/// A sync file on this computer, for instance in a folder that a cloud app keeps in step.
pub struct FileProvider {
    path: PathBuf,
}

impl FileProvider {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    fn write(&self, bytes: &[u8]) -> Result<Version, ProviderError> {
        FileStorage::new(&self.path)
            .write(bytes)
            .map_err(|error| ProviderError::Unavailable(error.to_string()))?;
        Ok(Version::of_content(bytes))
    }
}

impl StorageProvider for FileProvider {
    /// Another program can write between the check and the rename.
    fn guarantees(&self) -> Guarantees {
        Guarantees {
            conditional_write: Guarantee::BestEffort,
            atomic_write: Guarantee::Enforced,
        }
    }

    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(unavailable(&error)),
        };
        let limit = MAX_SYNC_FILE_LENGTH as u64;
        let mut bytes = Vec::new();
        file.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| unavailable(&error))?;
        if bytes.len() > MAX_SYNC_FILE_LENGTH {
            return Err(ProviderError::TooLarge);
        }
        let version = Version::of_content(&bytes);
        Ok(Some(Snapshot { bytes, version }))
    }

    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError> {
        match self.read()? {
            Some(found) if found.version == *expected => self.write(bytes),
            _ => Err(ProviderError::Conflict),
        }
    }

    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        if self
            .path
            .try_exists()
            .map_err(|error| unavailable(&error))?
        {
            return Err(ProviderError::Conflict);
        }
        self.write(bytes)
    }
}

fn unavailable(error: &io::Error) -> ProviderError {
    ProviderError::Unavailable(error.to_string())
}
