use mfa_core::vault::{Clock, KdfParams, Rng, Storage, SyncError, SyncStep, VaultSession};
use thiserror::Error;

use crate::provider::{ProviderError, StorageProvider};

/// How often a round starts over when the file changes under it.
const ATTEMPTS: usize = 3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
// Four independent facts about one round, not a state that an enum could name.
#[allow(clippy::struct_excessive_bools)]
pub struct RoundOutcome {
    pub wrote: bool,
    pub local_changed: bool,
    /// A read gave a file older than one this device has seen.
    pub older_than_seen: bool,
    /// A password this device replaced opens the file again.
    pub old_password_returned: bool,
}

/// Whatever the error, what had already been merged into the vault stays saved there.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum RoundError {
    /// Nothing is created: replacing a missing file is the user's decision (ADR-0018).
    #[error("there is no sync file where one is expected")]
    Missing,
    #[error("the sync file kept changing; try again later")]
    KeepsChanging,
    #[error(transparent)]
    Provider(#[from] ProviderError),
    #[error(transparent)]
    Sync(#[from] SyncError),
}

/// Reads the file, merges it into the vault, and writes it if it lacks something.
///
/// # Errors
/// See [`RoundError`]. A file that cannot be opened is never overwritten.
pub fn sync_round<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    provider: &mut (impl StorageProvider + ?Sized),
) -> Result<RoundOutcome, RoundError> {
    run(session, provider, VaultSession::sync)
}

/// A sync round that also locks the file with a new sync password.
///
/// # Errors
/// As [`sync_round`] and [`VaultSession::change_sync_password`].
pub fn change_password_round<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    provider: &mut (impl StorageProvider + ?Sized),
    device_password: &str,
    new_password: &str,
    kdf: KdfParams,
) -> Result<RoundOutcome, RoundError> {
    run(session, provider, |session, file| {
        session.change_sync_password(device_password, file, new_password, kdf)
    })
}

fn run<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    provider: &mut (impl StorageProvider + ?Sized),
    mut step: impl FnMut(&mut VaultSession<S, C, R>, &[u8]) -> Result<SyncStep, SyncError>,
) -> Result<RoundOutcome, RoundError> {
    let mut outcome = RoundOutcome::default();
    for _ in 0..ATTEMPTS {
        let found = provider.read()?.ok_or(RoundError::Missing)?;
        let result = step(session, &found.bytes)?;
        outcome.local_changed |= result.local_changed;
        outcome.older_than_seen |= result.older_than_seen;
        outcome.old_password_returned |= result.old_password_returned;
        let Some(upload) = result.upload else {
            return Ok(outcome);
        };
        match provider.replace(&upload.file, &found.version) {
            Ok(_) => {
                session.record_upload(&upload)?;
                outcome.wrote = true;
                return Ok(outcome);
            }
            Err(ProviderError::Conflict) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(RoundError::KeepsChanging)
}
