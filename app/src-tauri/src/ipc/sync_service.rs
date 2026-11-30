//! Setting up and running sync on top of the vault service (ADR-0018, ADR-0019). The page
//! never names a file: it is the one chosen in the app's own dialog, or the one stored in
//! the vault (ADR-0026).

use std::path::PathBuf;

use mfa_core::vault::{
    Clock, KdfParams, PendingJoin, PendingSyncSetup, ProviderConfig, Rng, Storage, SyncSecret,
};
use mfa_sync::{FileProvider, ProviderError, StorageProvider, sync_round};

use super::dto::{RevealedSyncSecret, SyncJoinPreview, SyncRoundView, SyncStatusView};
use super::error::{IpcError, IpcErrorCode};
use super::service::VaultService;

const FILE_PROVIDER: &str = "file";
const PATH_SETTING: &str = "path";

/// Something the user has started and not yet confirmed. Dropped when the vault locks.
pub(super) enum PendingSync {
    TurnOn {
        setup: Box<PendingSyncSetup>,
        file: PathBuf,
    },
    Join(Box<PendingJoin>),
}

impl<S: Storage, C: Clock + Clone, R: Rng> VaultService<S, C, R> {
    pub fn sync_status(&mut self) -> Result<SyncStatusView, IpcError> {
        self.require_unlocked()?;
        let location = match self.session.sync_status()? {
            Some(_) => Some(self.configured_file()?.display().to_string()),
            None => None,
        };
        Ok(SyncStatusView {
            enabled: location.is_some(),
            location,
        })
    }

    /// For the file dialog only: never to be reached with a path the page supplied.
    pub fn sync_file_chosen(&mut self, file: PathBuf) -> Result<(), IpcError> {
        self.require_unlocked()?;
        self.pending_sync = None;
        self.chosen_sync_file = Some(file);
        Ok(())
    }

    /// Prepares sync in a new file and shows the secret, so the user can keep it before
    /// anything is written.
    pub fn sync_begin_turn_on(
        &mut self,
        sync_password: &str,
        kdf: KdfParams,
    ) -> Result<RevealedSyncSecret, IpcError> {
        self.require_unlocked()?;
        let file = self.chosen_file()?;
        if FileProvider::new(&file).read()?.is_some() {
            return Err(IpcError::new(IpcErrorCode::SyncFileExists));
        }
        let setup = self
            .session
            .prepare_new_sync(sync_password, file_config(&file)?, kdf)?;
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
        FileProvider::new(file)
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
        let found = FileProvider::new(&file)
            .read()?
            .ok_or(IpcError::new(IpcErrorCode::SyncFileMissing))?;
        let pending =
            self.session
                .prepare_join(&found.bytes, secret, sync_password, file_config(&file)?)?;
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

    pub fn sync_now(&mut self) -> Result<SyncRoundView, IpcError> {
        self.require_unlocked()?;
        let mut provider = FileProvider::new(self.configured_file()?);
        let outcome = sync_round(&mut self.session, &mut provider)?;
        Ok(SyncRoundView::from(outcome))
    }

    pub fn sync_reveal_secret(
        &mut self,
        device_password: &str,
    ) -> Result<RevealedSyncSecret, IpcError> {
        self.require_unlocked()?;
        let secret = self.session.reveal_sync_secret(device_password)?;
        self.note_password_typed();
        Ok(RevealedSyncSecret::of(&secret))
    }

    pub fn sync_turn_off(&mut self, device_password: &str) -> Result<(), IpcError> {
        self.require_unlocked()?;
        self.session.disable_sync(device_password)?;
        self.note_password_typed();
        Ok(())
    }

    fn chosen_file(&self) -> Result<PathBuf, IpcError> {
        self.chosen_sync_file
            .clone()
            .ok_or_else(|| IpcError::invalid_input("no sync file has been chosen"))
    }

    /// Where the vault says the sync file is.
    fn configured_file(&mut self) -> Result<PathBuf, IpcError> {
        let config = self.session.sync_provider()?;
        match config.setting(PATH_SETTING) {
            Some(path) if config.kind() == FILE_PROVIDER => Ok(PathBuf::from(path)),
            _ => Err(IpcError::new(IpcErrorCode::Unsupported)),
        }
    }
}

fn file_config(file: &std::path::Path) -> Result<ProviderConfig, IpcError> {
    let path = file
        .to_str()
        .ok_or_else(|| IpcError::invalid_input("the file's path cannot be stored"))?;
    Ok(ProviderConfig::new(FILE_PROVIDER, [(PATH_SETTING, path)]))
}

fn nothing_pending() -> IpcError {
    IpcError::invalid_input("there is nothing waiting to be confirmed")
}
