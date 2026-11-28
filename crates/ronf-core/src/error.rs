use std::path::PathBuf;

use thiserror::Error;

#[derive(Error, Debug)]
pub enum DomainError {
    #[error("node not found: {0}")]
    NodeNotFound(String),
    #[error("invalid config: {0}")]
    ConfigInvalid(String),
    #[error("invalid mode: {0} (expected \"symlink\" or \"copy\")")]
    InvalidMode(String),
    #[error("path expansion failed: {0}")]
    Expand(String),
    #[error("unsupported state schema_version {found} (supported: {supported})")]
    StateVersion { found: u32, supported: u32 },
    #[error(
        "backup slot occupied at {0} — remove it or clean .ronf/backup/<id>/ to skip restoring"
    )]
    BackupSlotOccupied(PathBuf),
    #[error("another ronf instance is running (lock: {0})")]
    Locked(PathBuf),
    #[error(transparent)]
    Port(#[from] Box<dyn std::error::Error + Send + Sync>),
}

impl DomainError {
    pub fn port(e: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Port(Box::new(e))
    }
}
