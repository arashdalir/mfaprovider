use mfa_core::vault::ProviderConfig;
use thiserror::Error;

use crate::provider::StorageProvider;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum SetupError {
    #[error("this version does not know the storage provider \"{0}\"")]
    UnknownKind(String),
    #[error("the provider setting \"{0}\" is missing")]
    MissingSetting(&'static str),
    #[error("the file's path cannot be stored as text")]
    PathNotText,
}

/// One kind of storage (a file on this device, a cloud service). The sync core meets every kind
/// through this and [`StorageProvider`], so it cannot tell a built-in kind from another.
pub trait ProviderKind: Send + Sync {
    /// The name stored in the vault's provider setting; never changes once released.
    fn kind(&self) -> &'static str;

    /// What the screens call this kind.
    fn label(&self) -> &'static str;

    /// The provider for the storage `config` describes. It borrows from both, so a provider
    /// can use what the kind holds (a phone's document access, a sign-in service).
    ///
    /// # Errors
    /// [`SetupError::MissingSetting`] if `config` lacks what this kind needs.
    fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError>;

    /// Where the file is, in words a person can use; never a secret.
    ///
    /// # Errors
    /// As [`ProviderKind::open`].
    fn location(&self, config: &ProviderConfig) -> Result<String, SetupError>;
}

/// The kinds of storage this app can reach. Registering a kind again replaces the earlier one.
#[derive(Default)]
pub struct ProviderRegistry {
    kinds: Vec<Box<dyn ProviderKind>>,
}

impl ProviderRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, kind: impl ProviderKind + 'static) {
        self.kinds.retain(|known| known.kind() != kind.kind());
        self.kinds.push(Box::new(kind));
    }

    /// The registered kinds' `(kind, label)`, in the order registered.
    pub fn kinds(&self) -> impl Iterator<Item = (&'static str, &'static str)> + '_ {
        self.kinds.iter().map(|kind| (kind.kind(), kind.label()))
    }

    /// # Errors
    /// [`SetupError::UnknownKind`] for a kind that is not registered; or as
    /// [`ProviderKind::open`].
    pub fn open<'a>(
        &'a self,
        config: &'a ProviderConfig,
    ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
        self.kind_of(config)?.open(config)
    }

    /// # Errors
    /// As [`ProviderRegistry::open`].
    pub fn location(&self, config: &ProviderConfig) -> Result<String, SetupError> {
        self.kind_of(config)?.location(config)
    }

    fn kind_of(&self, config: &ProviderConfig) -> Result<&dyn ProviderKind, SetupError> {
        self.kinds
            .iter()
            .find(|kind| kind.kind() == config.kind())
            .map(AsRef::as_ref)
            .ok_or_else(|| SetupError::UnknownKind(config.kind().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryProvider;

    struct Memory(&'static str);

    impl ProviderKind for Memory {
        fn kind(&self) -> &'static str {
            "memory"
        }

        fn label(&self) -> &'static str {
            self.0
        }

        fn open<'a>(
            &'a self,
            _config: &'a ProviderConfig,
        ) -> Result<Box<dyn StorageProvider + 'a>, SetupError> {
            Ok(Box::new(MemoryProvider::new()))
        }

        fn location(&self, _config: &ProviderConfig) -> Result<String, SetupError> {
            Ok("in memory".to_owned())
        }
    }

    fn config(kind: &str) -> ProviderConfig {
        ProviderConfig::new(kind, [])
    }

    #[test]
    fn a_registered_kind_opens_and_says_where_the_file_is() {
        let mut registry = ProviderRegistry::new();
        registry.register(Memory("Memory"));
        let config = config("memory");
        assert!(registry.open(&config).unwrap().read().unwrap().is_none());
        assert_eq!(registry.location(&config).unwrap(), "in memory");
    }

    #[test]
    fn a_kind_that_is_not_registered_is_unknown() {
        let registry = ProviderRegistry::new();
        let config = config("webdav");
        assert_eq!(
            registry.location(&config).unwrap_err(),
            SetupError::UnknownKind("webdav".into())
        );
        assert!(registry.open(&config).is_err());
    }

    #[test]
    fn registering_a_kind_again_replaces_it() {
        let mut registry = ProviderRegistry::new();
        registry.register(Memory("First"));
        registry.register(Memory("Second"));
        assert_eq!(registry.kinds().collect::<Vec<_>>(), [("memory", "Second")]);
    }
}
