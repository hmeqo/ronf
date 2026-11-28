use std::{path::PathBuf, sync::Arc};

use anyhow::Result;
use ronf_core::{
    RonfSvc,
    ports::{BackupStore, FsRead, FsWrite},
};

use crate::infra::{
    config::{TomlConfigRepo, TomlConfigWatch},
    fs::LocalFileSystem,
    layout::RonfLayout,
    lock::{self, RepoLock},
    state::TomlStateRepo,
};

pub fn load(repo_root: PathBuf) -> Result<RonfSvc> {
    ensure_initialized(&repo_root)?;
    build(repo_root)
}

/// Mutating commands and the TUI hold the repo lock for their whole run.
pub fn load_locked(repo_root: PathBuf) -> Result<(RonfSvc, RepoLock)> {
    ensure_initialized(&repo_root)?;
    let lock = lock::acquire(&repo_root.join(".ronf/lock"))?;
    let svc = build(repo_root)?;
    Ok((svc, lock))
}

fn ensure_initialized(repo_root: &std::path::Path) -> Result<()> {
    if !RonfLayout::config(repo_root).exists() {
        anyhow::bail!(
            "ronf.toml not found in {}\nRun 'ronf init' to initialize this directory.",
            repo_root.display(),
        );
    }
    Ok(())
}

fn build(repo_root: PathBuf) -> Result<RonfSvc> {
    let config_path = RonfLayout::config(&repo_root);
    let fs = Arc::new(LocalFileSystem::new(repo_root.clone()));
    let fs_read: Arc<dyn FsRead> = fs.clone();
    let fs_write: Arc<dyn FsWrite> = fs.clone();
    let backup: Arc<dyn BackupStore> = fs;
    RonfSvc::new(
        Box::new(TomlConfigRepo::new(config_path.clone())),
        Box::new(TomlStateRepo::new(RonfLayout::state_file(&repo_root))),
        fs_read,
        fs_write,
        backup,
        Box::new(TomlConfigWatch::new(config_path)),
    )
}
