//! Setting up and running sync on top of the vault service (ADR-0018, ADR-0019). The page
//! never names a file: it is the one chosen in the app's own dialog, or the one stored in
//! the vault (ADR-0026).

use std::marker::PhantomData;
use std::sync::Arc;

use mfa_core::vault::{
    Clock, KdfParams, LeaveRecords, PendingJoin, PendingSyncSetup, ProviderConfig, Rng, Storage,
    SyncError, SyncId, SyncSecret, SyncStatus, SyncStep, Upload,
};
use mfa_sync::{
    ProviderError, ProviderRegistry, RoundOutcome, RoundSteps, StorageProvider, drive_round, look,
};

use super::auto_sync::{INTERVAL_CHOICES_MINUTES, SyncHealth};
use super::dto::{
    AutoSyncView, RevealedSyncSecret, SyncFailureView, SyncJoinPreview, SyncProblemView,
    SyncRoundView, SyncStatusView, SyncTargetView,
};
use super::error::{IpcError, IpcErrorCode};
use super::service::VaultService;
use super::sync_file::{DocumentAccess, SyncFile, builtin_registry};

/// Something the user has started and not yet confirmed. Dropped when the vault locks.
pub(super) enum PendingSync {
    TurnOn {
        setup: Box<PendingSyncSetup>,
        file: ProviderConfig,
    },
    Join(Box<PendingJoin>),
}

/// How a round reaches the service. A round needs the service only between file accesses, so
/// the app's own implementation locks it for each call and lets go while a file is read or
/// written: a slow cloud file then never freezes the screens (ADR-0032).
pub trait ServiceAccess<S: Storage, C: Clock + Clone, R: Rng> {
    fn with<T>(&self, action: impl FnOnce(&mut VaultService<S, C, R>) -> T) -> T;
}

/// Syncs every target, one after the other. A target that fails does not stop the others:
/// it is named in the result. Only when every target fails is that an error, the first
/// one's, so that a device with one target hears about it as before.
///
/// # Errors
/// The vault is locked, sync is off, or every target failed.
pub fn sync_now<S: Storage, C: Clock + Clone, R: Rng>(
    access: &impl ServiceAccess<S, C, R>,
) -> Result<SyncRoundView, IpcError> {
    let (statuses, providers, edits_at_start) = access.with(|service| {
        service.require_unlocked()?;
        let statuses = service.session.sync_statuses()?;
        if statuses.is_empty() {
            return Err(IpcError::from(SyncError::NotEnabled));
        }
        Ok((
            statuses,
            Arc::clone(&service.providers),
            service.session.user_edit_count(),
        ))
    })?;
    let mut view = SyncRoundView::from(RoundOutcome::default());
    let mut first_error = None;
    for status in &statuses {
        match sync_target(access, &providers, status.id) {
            Ok(outcome) => combine(&mut view, outcome),
            Err(error) => {
                view.failed.push(failure(status, &error));
                first_error.get_or_insert(error);
            }
        }
    }
    let result = match first_error {
        Some(error) if view.failed.len() == statuses.len() => Err(error),
        _ => Ok(view),
    };
    access.with(|service| service.round_ended(edits_at_start, &result));
    result
}

/// Whether the file of one target holds changes this device has not merged. Nothing is
/// merged or written, and the service is held only between the file accesses. The page puts
/// a time limit on it (ADR-0037); the read itself cannot be cancelled and is harmless.
///
/// # Errors
/// The vault is locked, the target is unknown, or its file cannot be read or opened.
pub fn sync_look<S: Storage, C: Clock + Clone, R: Rng>(
    access: &impl ServiceAccess<S, C, R>,
    target: &str,
) -> Result<bool, IpcError> {
    let target = parse_target(target)?;
    let (config, providers) = access.with(|service| {
        service.require_unlocked()?;
        Ok::<_, IpcError>((
            service.session.sync_provider(target)?,
            Arc::clone(&service.providers),
        ))
    })?;
    let mut provider = providers.open(&config)?;
    Ok(look(&mut provider, |file| {
        access.with(|service| service.session.has_unmerged_changes(target, file))
    })?)
}

fn sync_target<S: Storage, C: Clock + Clone, R: Rng>(
    access: &impl ServiceAccess<S, C, R>,
    providers: &ProviderRegistry,
    target: SyncId,
) -> Result<RoundOutcome, IpcError> {
    let config = access.with(|service| service.session.sync_provider(target))?;
    let mut provider = providers.open(&config)?;
    let mut steps = SharedSteps {
        access,
        target,
        vault: PhantomData,
    };
    Ok(drive_round(&mut provider, &mut steps)?)
}

/// Names the service types a [`SharedSteps`] is for, without holding any.
type Of<S, C, R> = PhantomData<fn() -> (S, C, R)>;

/// The vault's side of a round, each call holding the service only for its own length.
struct SharedSteps<'a, A, S, C, R> {
    access: &'a A,
    target: SyncId,
    vault: Of<S, C, R>,
}

impl<A, S, C, R> RoundSteps for SharedSteps<'_, A, S, C, R>
where
    A: ServiceAccess<S, C, R>,
    S: Storage,
    C: Clock + Clone,
    R: Rng,
{
    fn merge(&mut self, file: &[u8]) -> Result<SyncStep, SyncError> {
        self.access
            .with(|service| service.session.sync(self.target, file))
    }

    fn record(&mut self, upload: &Upload) -> Result<(), SyncError> {
        self.access
            .with(|service| service.session.record_upload(upload))
    }
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    /// Gives the service the phone's documents, for a sync file that is one (ADR-0029).
    #[must_use]
    pub fn with_documents(mut self, documents: Box<dyn DocumentAccess>) -> Self {
        self.providers = builtin_registry(documents);
        self
    }

    /// Notes how a round went, for the schedule and for the Sync screen.
    fn round_ended(&mut self, edits_at_start: u64, result: &Result<SyncRoundView, IpcError>) {
        let now = self.now();
        let succeeded = result.as_ref().is_ok_and(|view| view.failed.is_empty());
        self.schedule
            .round_ended(succeeded, edits_at_start, now.monotonic_ms);
        self.health.record(result, now.unix_ms);
    }

    /// Called every second by the shell's ticker. True when a round is due now: the caller then
    /// runs [`sync_now`] and afterwards [`Self::auto_sync_stopped`].
    pub fn auto_sync_due(&mut self) -> bool {
        let now = self.now().monotonic_ms;
        let unlocked = self.session.is_unlocked();
        self.schedule
            .observe(unlocked, self.session.user_edit_count(), now);
        if !unlocked {
            self.health = SyncHealth::default();
        }
        let due = self.schedule.is_due(now) && self.has_targets();
        if due {
            self.schedule.started();
        }
        due
    }

    pub fn auto_sync_stopped(&mut self) {
        self.schedule.stopped();
    }

    fn has_targets(&mut self) -> bool {
        self.session
            .sync_statuses()
            .is_ok_and(|statuses| !statuses.is_empty())
    }

    pub fn set_auto_sync(&mut self, enabled: bool, interval_minutes: u32) -> Result<(), IpcError> {
        if !INTERVAL_CHOICES_MINUTES.contains(&interval_minutes) {
            return Err(IpcError::invalid_input(
                "that is not one of the sync intervals",
            ));
        }
        let mut settings = self.device.load();
        settings.auto_sync = enabled;
        settings.auto_sync_minutes = interval_minutes;
        self.device
            .save(&settings)
            .map_err(|_| IpcError::new(IpcErrorCode::StorageFailed))?;
        let now = self.now().monotonic_ms;
        self.schedule
            .change_settings(settings.auto_sync_settings(), now);
        Ok(())
    }

    /// The user has read the warnings of earlier rounds.
    pub fn sync_warnings_seen(&mut self) {
        self.health.warnings_seen();
    }

    pub fn sync_status(&mut self) -> Result<SyncStatusView, IpcError> {
        self.require_unlocked()?;
        let mut targets = Vec::new();
        for status in self.session.sync_statuses()? {
            let location = self
                .providers
                .location(&self.session.sync_provider(status.id)?)?;
            targets.push(SyncTargetView {
                id: encode_target(status.id),
                name: status.name,
                location,
                is_default: status.is_default,
            });
        }
        let auto = self.auto_sync_view(!targets.is_empty());
        Ok(SyncStatusView {
            auto,
            enabled: !targets.is_empty(),
            location: targets
                .iter()
                .find(|target| target.is_default)
                .map(|target| target.location.clone()),
            targets,
        })
    }

    fn auto_sync_view(&self, sync_on: bool) -> AutoSyncView {
        let settings = self.schedule.settings();
        let in_step = self.schedule.in_step();
        AutoSyncView {
            enabled: settings.enabled,
            interval_minutes: settings.interval_minutes,
            in_step,
            needs_attention: sync_on
                && (!settings.enabled
                    || !in_step
                    || self.health.older_than_seen
                    || self.health.old_password_returned),
            last_good_ms: self.health.last_good_unix_ms,
            problem: self.health.problem.map(|problem| SyncProblemView {
                code: problem.code,
                since_ms: problem.since_unix_ms,
            }),
            older_than_seen: self.health.older_than_seen,
            old_password_returned: self.health.old_password_returned,
        }
    }

    /// For the file dialog only: never to be reached with a path the page supplied. Returns
    /// where the file is, for the screen.
    pub fn sync_file_chosen(&mut self, file: impl Into<SyncFile>) -> Result<String, IpcError> {
        self.require_unlocked()?;
        let config = file.into().config()?;
        let shown = self.providers.location(&config)?;
        self.pending_sync = None;
        self.chosen_sync_file = Some(config);
        Ok(shown)
    }

    /// Prepares sync in a new file, as another target if there already is one, and shows the
    /// secret, so the user can keep it before anything is written.
    pub fn sync_begin_turn_on(
        &mut self,
        sync_password: &str,
        kdf: KdfParams,
    ) -> Result<RevealedSyncSecret, IpcError> {
        self.require_unlocked()?;
        let file = self.chosen_file()?;
        if self.providers.open(&file)?.read()?.is_some() {
            return Err(IpcError::new(IpcErrorCode::SyncFileExists));
        }
        let setup = self
            .session
            .prepare_new_sync(sync_password, file.clone(), kdf)?;
        let shown = RevealedSyncSecret::of(setup.sync_secret());
        let setup = Box::new(setup);
        self.pending_sync = Some(PendingSync::TurnOn { setup, file });
        Ok(shown)
    }

    /// Creates the file and turns sync on.
    pub fn sync_finish_turn_on(&mut self) -> Result<(), IpcError> {
        self.require_unlocked()?;
        let Some(PendingSync::TurnOn { setup, file }) = &self.pending_sync else {
            return Err(nothing_pending());
        };
        self.providers
            .open(file)?
            .create(setup.file())
            .map_err(|error| match error {
                ProviderError::Conflict => IpcError::new(IpcErrorCode::SyncFileExists),
                other => IpcError::from(other),
            })?;
        let Some(PendingSync::TurnOn { setup, .. }) = self.pending_sync.take() else {
            return Err(nothing_pending());
        };
        self.session.commit_new_sync(*setup)?;
        self.chosen_sync_file = None;
        Ok(())
    }

    /// Opens the chosen file and says what joining would do; changes nothing.
    pub fn sync_preview_join(
        &mut self,
        secret: &str,
        sync_password: &str,
    ) -> Result<SyncJoinPreview, IpcError> {
        self.require_unlocked()?;
        let file = self.chosen_file()?;
        let secret = SyncSecret::parse(secret)?;
        let found = self
            .providers
            .open(&file)?
            .read()?
            .ok_or(IpcError::new(IpcErrorCode::SyncFileMissing))?;
        let pending = self
            .session
            .prepare_join(&found.bytes, secret, sync_password, file)?;
        let preview = self.session.preview_join(&pending)?;
        self.pending_sync = Some(PendingSync::Join(Box::new(pending)));
        Ok(SyncJoinPreview::from(preview))
    }

    /// Joins. What the file lacks is written by the next [`Self::sync_now`].
    pub fn sync_finish_join(&mut self) -> Result<(), IpcError> {
        self.require_unlocked()?;
        match self.pending_sync.take() {
            Some(PendingSync::Join(pending)) => {
                self.session.commit_join(*pending)?;
                self.chosen_sync_file = None;
                Ok(())
            }
            other => {
                self.pending_sync = other;
                Err(nothing_pending())
            }
        }
    }

    pub fn sync_cancel(&mut self) {
        self.pending_sync = None;
        self.chosen_sync_file = None;
    }

    pub fn sync_reveal_secret(
        &mut self,
        target: &str,
        device_password: &str,
    ) -> Result<RevealedSyncSecret, IpcError> {
        self.require_unlocked()?;
        let secret = self
            .session
            .reveal_sync_secret(parse_target(target)?, device_password)?;
        self.note_password_typed();
        Ok(RevealedSyncSecret::of(&secret))
    }

    /// Forgets the target. Its accounts stay on this device, or are removed if
    /// `keep_records` is false; the file is left alone.
    pub fn sync_turn_off(
        &mut self,
        target: &str,
        device_password: &str,
        keep_records: bool,
    ) -> Result<(), IpcError> {
        self.require_unlocked()?;
        let records = if keep_records {
            LeaveRecords::Keep
        } else {
            LeaveRecords::Remove
        };
        self.session
            .disable_sync(parse_target(target)?, device_password, records)?;
        self.note_password_typed();
        Ok(())
    }

    pub fn sync_rename(&mut self, target: &str, name: &str) -> Result<(), IpcError> {
        self.require_unlocked()?;
        Ok(self.session.rename_sync(parse_target(target)?, name)?)
    }

    pub fn sync_set_default(&mut self, target: &str) -> Result<(), IpcError> {
        self.require_unlocked()?;
        Ok(self.session.set_default_sync(parse_target(target)?)?)
    }

    fn chosen_file(&self) -> Result<ProviderConfig, IpcError> {
        self.chosen_sync_file
            .clone()
            .ok_or_else(|| IpcError::invalid_input("no sync file has been chosen"))
    }
}

fn combine(view: &mut SyncRoundView, outcome: RoundOutcome) {
    view.wrote |= outcome.wrote;
    view.local_changed |= outcome.local_changed;
    view.older_than_seen |= outcome.older_than_seen;
    view.old_password_returned |= outcome.old_password_returned;
}

fn failure(status: &SyncStatus, error: &IpcError) -> SyncFailureView {
    SyncFailureView {
        target: encode_target(status.id),
        name: status.name.clone(),
        code: error.code,
    }
}

/// A target's id as the page sees it: lowercase hex.
pub(super) fn encode_target(id: SyncId) -> String {
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn parse_target(text: &str) -> Result<SyncId, IpcError> {
    let invalid = || IpcError::invalid_input("that is not a sync target");
    if text.len() != 2 * std::mem::size_of::<SyncId>() || !text.is_ascii() {
        return Err(invalid());
    }
    let mut id = SyncId::default();
    for (byte, pair) in id.iter_mut().zip(text.as_bytes().chunks(2)) {
        let digits = std::str::from_utf8(pair).map_err(|_| invalid())?;
        *byte = u8::from_str_radix(digits, 16).map_err(|_| invalid())?;
    }
    Ok(id)
}

fn nothing_pending() -> IpcError {
    IpcError::invalid_input("there is nothing waiting to be confirmed")
}
