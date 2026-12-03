//! The encrypted vault: data model, payload and file container (ADR-0011).

mod clock;
mod codes;
mod container;
mod entries;
mod error;
mod folder_merge;
mod folders;
mod kdf;
mod merge;
mod migrate;
mod model;
mod payload;
mod rng;
mod session;
mod storage;
mod sync_file;
mod sync_secret;
mod sync_state;
mod targets;
#[cfg(test)]
mod test_support;

pub use clock::Clock;
pub use codes::{CodeOutcome, EntryCode};
pub use container::{create, open, open_with_key, OpenedVault, VAULT_KEY_LENGTH};
pub use entries::{EntryChanges, EntryError, ImportOp, NewEntry};
pub use error::VaultError;
pub use folder_merge::FolderMergePlan;
pub use folders::{FolderChanges, NewFolder, MAX_FOLDER_NAME_CHARS};
pub use kdf::{run_kdf_benchmark, tune_kdf_params, KdfParams};
pub use merge::{merge, Merged};
pub use model::{Entry, EntryId, Extra, Folder, Placement, Tombstone, VaultData};
pub use rng::Rng;
pub use session::{
    JoinPreview, LockPolicy, PendingJoin, PendingMove, PendingSyncSetup, SessionError, SyncError,
    SyncStatus, SyncStep, SystemEvent, Upload, VaultSession, MIN_SYNC_PASSWORD_CHARS,
};
pub use storage::{MemoryStorage, Storage, StorageError};
pub use sync_file::{
    open_with_master_key, open_with_password, MasterKey, OpenedSyncFile, SyncFileError, SyncHeader,
    SyncId, MAX_SYNC_FILE_LENGTH, SYNC_ID_LENGTH,
};
pub use sync_secret::{SyncSecret, SyncSecretError, SYNC_SECRET_LENGTH};
pub use sync_state::{ProviderConfig, SyncState};
pub use targets::LeaveRecords;
