use mfa_core::vault::{
    Clock, KdfParams, ProviderConfig, Rng, Storage, SyncError, SyncId, SyncStep, Upload,
    VaultSession,
};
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

/// Reads the file of `target`, merges it into the vault, and writes it if it lacks something.
///
/// # Errors
/// See [`RoundError`]. A file that cannot be opened is never overwritten.
pub fn sync_round<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    target: SyncId,
    provider: &mut (impl StorageProvider + ?Sized),
) -> Result<RoundOutcome, RoundError> {
    run(session, provider, |session, file| {
        session.sync(target, file)
    })
}

/// A sync round that also locks the file with a new sync password.
///
/// # Errors
/// As [`sync_round`] and [`VaultSession::change_sync_password`].
pub fn change_password_round<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    target: SyncId,
    provider: &mut (impl StorageProvider + ?Sized),
    device_password: &str,
    new_password: &str,
    kdf: KdfParams,
) -> Result<RoundOutcome, RoundError> {
    run(session, provider, |session, file| {
        session.change_sync_password(target, device_password, file, new_password, kdf)
    })
}

/// Moves the sync file (ADR-0019). If nothing is at the new place, the file is copied there;
/// if a file is there already, because another device moved it, it is left as it is. The
/// device follows only if what is there opens with its keys. The old file stays.
///
/// # Errors
/// See [`RoundError`] and [`VaultSession::prepare_move`]. On an error the device keeps
/// using the old place.
pub fn move_round<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    target: SyncId,
    from: &mut (impl StorageProvider + ?Sized),
    to: &mut (impl StorageProvider + ?Sized),
    device_password: &str,
    new_place: ProviderConfig,
) -> Result<(), RoundError> {
    let pending = session.prepare_move(target, device_password, new_place)?;
    if to.read()?.is_none() {
        let original = from.read()?.ok_or(RoundError::Missing)?;
        to.create(&original.bytes)?;
    }
    let found = to.read()?.ok_or(RoundError::Missing)?;
    Ok(session.commit_move(pending, &found.bytes)?)
}

/// The parts of a round that need the vault. A caller that shares the vault between threads
/// implements this so that it holds the vault only inside each call, never while the provider
/// reads or writes a file, which can take long (ADR-0032).
pub trait RoundSteps {
    /// Merges the file that was read into the vault.
    ///
    /// # Errors
    /// As [`VaultSession::sync`]; also if the vault was locked since the round began.
    fn merge(&mut self, file: &[u8]) -> Result<SyncStep, SyncError>;

    /// Notes that `upload` is now in the file.
    ///
    /// # Errors
    /// As [`VaultSession::record_upload`].
    fn record(&mut self, upload: &Upload) -> Result<(), SyncError>;
}

/// Runs a round: read, merge, write only if the file is still the version that was read, and
/// start over a few times if it is not. `steps` is called between the file accesses only.
///
/// # Errors
/// See [`RoundError`].
pub fn drive_round(
    provider: &mut (impl StorageProvider + ?Sized),
    steps: &mut impl RoundSteps,
) -> Result<RoundOutcome, RoundError> {
    let mut outcome = RoundOutcome::default();
    for _ in 0..ATTEMPTS {
        let found = provider.read()?.ok_or(RoundError::Missing)?;
        let result = steps.merge(&found.bytes)?;
        outcome.local_changed |= result.local_changed;
        outcome.older_than_seen |= result.older_than_seen;
        outcome.old_password_returned |= result.old_password_returned;
        let Some(upload) = result.upload else {
            return Ok(outcome);
        };
        match provider.replace(&upload.file, &found.version) {
            Ok(_) => {
                steps.record(&upload)?;
                outcome.wrote = true;
                return Ok(outcome);
            }
            Err(ProviderError::Conflict) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(RoundError::KeepsChanging)
}

/// Reads the file and asks `has_unmerged_changes` about it (ADR-0037). Nothing is merged or
/// written. Like a round, it holds nothing of the vault while the file is read.
///
/// # Errors
/// See [`RoundError`].
pub fn look(
    provider: &mut (impl StorageProvider + ?Sized),
    has_unmerged_changes: impl FnOnce(&[u8]) -> Result<bool, SyncError>,
) -> Result<bool, RoundError> {
    let found = provider.read()?.ok_or(RoundError::Missing)?;
    Ok(has_unmerged_changes(&found.bytes)?)
}

/// The steps of a round on a vault the caller holds for the whole round.
struct InSession<'a, S: Storage, C: Clock, R: Rng, M> {
    session: &'a mut VaultSession<S, C, R>,
    merge: M,
}

impl<S: Storage, C: Clock, R: Rng, M> RoundSteps for InSession<'_, S, C, R, M>
where
    M: FnMut(&mut VaultSession<S, C, R>, &[u8]) -> Result<SyncStep, SyncError>,
{
    fn merge(&mut self, file: &[u8]) -> Result<SyncStep, SyncError> {
        (self.merge)(self.session, file)
    }

    fn record(&mut self, upload: &Upload) -> Result<(), SyncError> {
        self.session.record_upload(upload)
    }
}

fn run<S: Storage, C: Clock, R: Rng>(
    session: &mut VaultSession<S, C, R>,
    provider: &mut (impl StorageProvider + ?Sized),
    merge: impl FnMut(&mut VaultSession<S, C, R>, &[u8]) -> Result<SyncStep, SyncError>,
) -> Result<RoundOutcome, RoundError> {
    drive_round(provider, &mut InSession { session, merge })
}
