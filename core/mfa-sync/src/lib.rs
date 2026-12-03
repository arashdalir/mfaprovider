//! Where the sync file is stored, and the round that keeps a vault in step with it
//! (ADR-0008, ADR-0019). Providers see only encrypted bytes.

pub mod conformance;
mod file;
mod memory;
mod provider;
mod registry;
mod round;

pub use file::{FileKind, FileProvider};
pub use memory::MemoryProvider;
pub use provider::{Guarantee, Guarantees, ProviderError, Snapshot, StorageProvider, Version};
pub use registry::{ProviderKind, ProviderRegistry, SetupError};
pub use round::{
    change_password_round, drive_round, look, move_round, sync_round, RoundError, RoundOutcome,
    RoundSteps,
};
