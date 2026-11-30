//! Where the sync file is stored, and the round that keeps a vault in step with it
//! (ADR-0008, ADR-0019). Providers see only encrypted bytes.

pub mod conformance;
mod file;
mod memory;
mod provider;
mod round;

pub use file::FileProvider;
pub use memory::MemoryProvider;
pub use provider::{Guarantee, Guarantees, ProviderError, Snapshot, StorageProvider, Version};
pub use round::{change_password_round, move_round, sync_round, RoundError, RoundOutcome};
