//! What a joined device remembers about its sync file (ADR-0018). It lives only inside the
//! encrypted local vault: never in a sync file, an export or another device's vault.

use std::collections::BTreeMap;
use std::fmt;

use zeroize::Zeroizing;

use super::sync_file::{MasterKey, SyncId};
use super::sync_secret::SyncSecret;

#[derive(PartialEq, Eq)]
pub struct SyncState {
    pub sync_id: SyncId,
    pub master_key: MasterKey,
    pub sync_secret: SyncSecret,
    /// How this device reaches the file.
    pub provider: ProviderConfig,
    /// The highest revision of the file this device has seen or written.
    pub highest_revision: u64,
}

impl fmt::Debug for SyncState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SyncState(<redacted>)")
    }
}

/// Which storage provider holds the sync file for this device, and what it needs to reach
/// it (ADR-0019). The core does not interpret it. Settings may include a password or token.
#[derive(Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    kind: String,
    settings: BTreeMap<String, Zeroizing<String>>,
}

impl ProviderConfig {
    pub fn new<'a>(
        kind: impl Into<String>,
        settings: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Self {
        Self {
            kind: kind.into(),
            settings: settings
                .into_iter()
                .map(|(name, value)| (name.to_owned(), Zeroizing::new(value.to_owned())))
                .collect(),
        }
    }

    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    #[must_use]
    pub fn setting(&self, name: &str) -> Option<&str> {
        self.settings.get(name).map(|value| value.as_str())
    }

    pub fn settings(&self) -> impl Iterator<Item = (&str, &str)> {
        self.settings
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}

impl fmt::Debug for ProviderConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProviderConfig({}, <settings redacted>)", self.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_settings_never_appear_in_debug_output() {
        let config = ProviderConfig::new("webdav", [("password", "hunter2-app-password")]);
        let shown = format!("{config:?}");
        assert!(shown.contains("webdav"));
        assert!(!shown.contains("hunter2"));
    }
}
