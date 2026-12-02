//! What a joined device remembers about its sync file (ADR-0018). It lives only inside the
//! encrypted local vault: never in a sync file, an export or another device's vault.

use std::collections::BTreeMap;
use std::fmt;

use zeroize::Zeroizing;

use super::sync_file::{LockId, MasterKey, SyncId};
use super::sync_secret::SyncSecret;

/// The name a target has until the user chooses one.
pub const DEFAULT_SYNC_NAME: &str = "Sync";

#[derive(PartialEq, Eq)]
pub struct SyncState {
    /// What the user calls this target ("Work", "Private"); never shared.
    pub name: String,
    pub sync_id: SyncId,
    pub master_key: MasterKey,
    pub sync_secret: SyncSecret,
    /// How this device reaches the file.
    pub provider: ProviderConfig,
    /// The highest revision of the file this device has seen or written.
    pub highest_revision: u64,
    /// Set while this device still watches for the password it replaced.
    pub password_change: Option<PasswordChange>,
}

/// A password change this device wrote and has not seen in the file again (ADR-0019). A
/// device writing from an old copy can put a replaced password lock back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasswordChange {
    pub new_lock: LockId,
    pub old_locks: Vec<LockId>,
}

impl SyncState {
    /// Looks at the lock of a file just read, and says whether this device has replaced
    /// it. Any other lock ends the watch: the new one has arrived, or has itself been
    /// replaced by another device.
    pub(super) fn check_lock(&mut self, seen: &LockId) -> bool {
        let replaced = self
            .password_change
            .as_ref()
            .is_some_and(|change| change.old_locks.contains(seen));
        if !replaced {
            self.password_change = None;
        }
        replaced
    }

    /// What to watch for once `new_lock` has been written over `current`. Locks from an
    /// earlier change that is still being watched stay on the list.
    pub(super) fn change_of_lock(&self, current: LockId, new_lock: LockId) -> PasswordChange {
        let mut old_locks = self
            .password_change
            .as_ref()
            .map_or_else(Vec::new, |earlier| {
                let mut locks = earlier.old_locks.clone();
                locks.push(earlier.new_lock);
                locks
            });
        if !old_locks.contains(&current) {
            old_locks.push(current);
        }
        PasswordChange {
            new_lock,
            old_locks,
        }
    }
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
