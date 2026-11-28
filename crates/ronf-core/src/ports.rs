use std::time::SystemTime;

use super::{
    config::{Config, Entry},
    decide::TargetState,
    error::DomainError,
    ids::{ModName, NodeId, OptName, ProfileName},
    paths::{RepoPath, SystemPath},
    state::{BackupRecord, StateSnapshot},
};

pub trait ConfigRepo {
    fn load(&self) -> Result<Config, DomainError>;
    fn add_entry(
        &mut self,
        mod_name: &ModName,
        opt_name: Option<&OptName>,
        entry: &Entry,
    ) -> Result<(), DomainError>;
    fn remove_node(&mut self, id: &NodeId) -> Result<(), DomainError>;
    fn upsert_profile(&mut self, name: &ProfileName, mods: &[ModName]) -> Result<(), DomainError>;
    fn remove_profile(&mut self, name: &ProfileName) -> Result<(), DomainError>;
}

pub trait StateStore {
    fn load(&mut self) -> Result<StateSnapshot, DomainError>;
    fn save(&mut self, state: &StateSnapshot) -> Result<(), DomainError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFingerprint(pub String);

pub trait FsRead {
    fn source_fingerprint(
        &self,
        source: &RepoPath,
    ) -> Result<Option<SourceFingerprint>, DomainError>;
    fn source_exists(&self, source: &RepoPath) -> Result<bool, DomainError>;
    fn target_state(
        &self,
        target: &SystemPath,
        source: &RepoPath,
    ) -> Result<TargetState, DomainError>;
    fn target_parent_blocked(&self, target: &SystemPath) -> Result<bool, DomainError>;
}

pub trait FsWrite {
    fn create_link(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError>;
    fn copy_tree(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError>;
    fn remove(&self, target: &SystemPath) -> Result<(), DomainError>;
    fn prune_empty_dirs(&self, start: &SystemPath);
    /// Rename an existing system target into the repo. Returns whether a move happened.
    fn adopt(&self, target: &SystemPath, source: &RepoPath) -> Result<bool, DomainError>;
    fn restore_adopted(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError>;
}

pub trait BackupStore {
    fn backup(&self, id: &NodeId, target: &SystemPath)
    -> Result<Option<BackupRecord>, DomainError>;
    /// `false` means the recorded backup file is gone; the caller falls back to removal.
    fn restore(&self, record: &BackupRecord) -> Result<bool, DomainError>;
    fn prune_empty(&self, id: &NodeId);
}

pub trait ConfigWatch {
    fn modified(&self) -> Result<Option<SystemTime>, DomainError>;
}
