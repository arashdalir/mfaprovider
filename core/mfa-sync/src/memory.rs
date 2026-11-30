use crate::provider::{Guarantee, Guarantees, ProviderError, Snapshot, StorageProvider, Version};

/// A provider in memory for tests, which can be told to misbehave the way real storage
/// does. Putting earlier contents back stands for a write made from an old copy.
#[derive(Default)]
pub struct MemoryProvider {
    contents: Option<Vec<u8>>,
    next_change: Option<Vec<u8>>,
    always_conflicting: bool,
    interrupting: bool,
}

impl MemoryProvider {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn contents(&self) -> Option<Vec<u8>> {
        self.contents.clone()
    }

    pub fn set_contents(&mut self, contents: Option<Vec<u8>>) {
        self.contents = contents;
    }

    /// Another writer gets in between the next read and the write that follows it.
    pub fn change_before_next_write(&mut self, contents: Vec<u8>) {
        self.next_change = Some(contents);
    }

    /// While `true`, every replace is refused as if the file had just changed.
    pub fn keep_conflicting(&mut self, conflicting: bool) {
        self.always_conflicting = conflicting;
    }

    /// The next write stops half way and leaves what it had written.
    pub fn interrupt_next_write(&mut self) {
        self.interrupting = true;
    }

    fn write(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        if std::mem::take(&mut self.interrupting) {
            self.contents = Some(bytes[..bytes.len() / 2].to_vec());
            return Err(ProviderError::Unavailable("simulated interruption".into()));
        }
        self.contents = Some(bytes.to_vec());
        Ok(Version::of_content(bytes))
    }
}

impl StorageProvider for MemoryProvider {
    fn guarantees(&self) -> Guarantees {
        Guarantees {
            conditional_write: Guarantee::BestEffort,
            atomic_write: Guarantee::BestEffort,
        }
    }

    fn read(&mut self) -> Result<Option<Snapshot>, ProviderError> {
        Ok(self.contents.as_ref().map(|bytes| Snapshot {
            bytes: bytes.clone(),
            version: Version::of_content(bytes),
        }))
    }

    fn replace(&mut self, bytes: &[u8], expected: &Version) -> Result<Version, ProviderError> {
        if let Some(change) = self.next_change.take() {
            self.contents = Some(change);
        }
        let current = self.contents.as_deref().map(Version::of_content);
        if self.always_conflicting || current.as_ref() != Some(expected) {
            return Err(ProviderError::Conflict);
        }
        self.write(bytes)
    }

    fn create(&mut self, bytes: &[u8]) -> Result<Version, ProviderError> {
        if self.contents.is_some() {
            return Err(ProviderError::Conflict);
        }
        self.write(bytes)
    }
}
