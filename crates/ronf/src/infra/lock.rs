use std::{
    fs::{self, File, OpenOptions},
    path::Path,
};

use fs2::FileExt;
use ronf_core::error::DomainError;

/// Advisory exclusive lock held for the lifetime of a mutating CLI/TUI run.
pub struct RepoLock {
    _file: File,
}

pub fn acquire(path: &Path) -> Result<RepoLock, DomainError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(DomainError::port)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(DomainError::port)?;
    match file.try_lock_exclusive() {
        Ok(()) => Ok(RepoLock { _file: file }),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
            Err(DomainError::Locked(path.to_path_buf()))
        }
        Err(e) => Err(DomainError::port(e)),
    }
}
