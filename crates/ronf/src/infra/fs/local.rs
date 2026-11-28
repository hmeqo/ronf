use std::{
    fs,
    path::{Path, PathBuf},
};

use ronf_core::{
    decide::TargetState,
    error::DomainError,
    ids::NodeId,
    paths::{RepoPath, SystemPath},
    ports::{BackupStore, FsRead, FsWrite, SourceFingerprint},
    state::BackupRecord,
};

use super::{copy::mirror_dir, hash::hash_tree};
use crate::infra::layout::RonfLayout;

#[derive(Debug)]
pub struct LocalFileSystem {
    repo_root: PathBuf,
}

impl LocalFileSystem {
    pub fn new(repo_root: PathBuf) -> Self {
        Self { repo_root }
    }

    fn abs_source(&self, path: &RepoPath) -> PathBuf {
        self.repo_root.join(&path.0)
    }

    fn symlink_points_to(&self, target: &Path, source: &RepoPath) -> bool {
        let Ok(dest) = target.read_link() else {
            return false;
        };
        let dest = if dest.is_absolute() {
            dest
        } else {
            match target.parent() {
                Some(parent) => parent.join(&dest),
                None => return false,
            }
        };
        let (Ok(dest), Ok(src)) = (dest.canonicalize(), self.abs_source(source).canonicalize())
        else {
            return false;
        };
        dest == src
    }
}

impl FsRead for LocalFileSystem {
    fn source_fingerprint(
        &self,
        source: &RepoPath,
    ) -> Result<Option<SourceFingerprint>, DomainError> {
        let full = self.abs_source(source);
        // metadata 跟随链接：仓库里的 source 允许是符号链接；悬空链接视为缺失。
        let md = match fs::metadata(&full) {
            Ok(md) => md,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(DomainError::port(e)),
        };
        if md.is_dir() {
            return Ok(Some(SourceFingerprint(hash_tree(&full)?)));
        }
        let data = fs::read(&full).map_err(DomainError::port)?;
        Ok(Some(SourceFingerprint(
            blake3::hash(&data).to_hex().to_string(),
        )))
    }

    fn source_exists(&self, source: &RepoPath) -> Result<bool, DomainError> {
        Ok(self.abs_source(source).exists())
    }

    fn target_state(
        &self,
        target: &SystemPath,
        source: &RepoPath,
    ) -> Result<TargetState, DomainError> {
        let p = &target.0;
        if p.read_link().is_ok() {
            return Ok(TargetState::Symlink {
                points_to_source: self.symlink_points_to(p, source),
            });
        }
        match fs::metadata(p) {
            Ok(md) if md.is_dir() => Ok(TargetState::Dir),
            Ok(_) => Ok(TargetState::File),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(TargetState::Missing),
            Err(e) => Err(DomainError::port(e)),
        }
    }

    fn target_parent_blocked(&self, target: &SystemPath) -> Result<bool, DomainError> {
        let Some(parent) = target.0.parent() else {
            return Ok(false);
        };
        // 父路径缺失不阻塞——create_dir_all 会创建；symlink 跟随到实际目标。
        match fs::symlink_metadata(parent) {
            Ok(md) if md.file_type().is_symlink() => match fs::metadata(parent) {
                Ok(md) => Ok(!md.is_dir()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
                Err(e) => Err(DomainError::port(e)),
            },
            Ok(md) => Ok(!md.is_dir()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(DomainError::port(e)),
        }
    }
}

impl FsWrite for LocalFileSystem {
    fn create_link(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        let src = fs::canonicalize(self.abs_source(source)).map_err(DomainError::port)?;
        if let Some(p) = target.0.parent() {
            fs::create_dir_all(p).map_err(DomainError::port)?;
        }
        std::os::unix::fs::symlink(&src, &target.0).map_err(DomainError::port)?;
        Ok(())
    }

    fn copy_tree(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        let src = self.abs_source(source);
        if let Some(p) = target.0.parent() {
            fs::create_dir_all(p).map_err(DomainError::port)?;
        }
        if src.is_dir() {
            mirror_dir(&src, &target.0)?;
        } else {
            if target.0.is_symlink() {
                fs::remove_file(&target.0).map_err(DomainError::port)?;
            } else if target.0.is_dir() {
                fs::remove_dir_all(&target.0).map_err(DomainError::port)?;
            }
            fs::copy(&src, &target.0).map_err(DomainError::port)?;
        }
        Ok(())
    }

    fn remove(&self, target: &SystemPath) -> Result<(), DomainError> {
        let p = &target.0;
        if p.is_symlink() || p.is_file() {
            fs::remove_file(p).map_err(DomainError::port)?;
        } else if p.is_dir() {
            fs::remove_dir_all(p).map_err(DomainError::port)?;
        }
        Ok(())
    }

    fn prune_empty_dirs(&self, start: &SystemPath) {
        let mut cur = match start.0.parent() {
            Some(p) => p.to_path_buf(),
            None => return,
        };
        let repo = &self.repo_root;
        if !cur.is_absolute() {
            cur = repo.join(&cur);
        }
        while cur.starts_with(repo) && cur != *repo {
            if fs::read_dir(&cur)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
            {
                let _ = fs::remove_dir(&cur);
            }
            match cur.parent() {
                Some(p) => cur = p.to_path_buf(),
                None => break,
            }
        }
    }

    fn adopt(&self, target: &SystemPath, source: &RepoPath) -> Result<bool, DomainError> {
        if !target.0.exists() && !target.0.is_symlink() {
            return Ok(false);
        }
        let source_path = self.abs_source(source);
        if let Some(p) = source_path.parent() {
            fs::create_dir_all(p).map_err(DomainError::port)?;
        }
        fs::rename(&target.0, &source_path).map_err(DomainError::port)?;
        Ok(true)
    }

    fn restore_adopted(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        if let Some(p) = target.0.parent() {
            fs::create_dir_all(p).map_err(DomainError::port)?;
        }
        fs::rename(self.abs_source(source), &target.0).map_err(DomainError::port)?;
        Ok(())
    }
}

impl BackupStore for LocalFileSystem {
    fn backup(
        &self,
        id: &NodeId,
        target: &SystemPath,
    ) -> Result<Option<BackupRecord>, DomainError> {
        let p = &target.0;
        if p.is_symlink() {
            fs::remove_file(p).map_err(DomainError::port)?;
            return Ok(None);
        }
        if !p.exists() {
            return Ok(None);
        }
        let dir = RonfLayout::backup_dir(&self.repo_root).join(id.to_string());
        let filename = p.file_name().unwrap_or_default();
        let dest = dir.join(filename);
        if dest.exists() {
            return Err(DomainError::BackupSlotOccupied(dest));
        }
        fs::create_dir_all(&dir).map_err(DomainError::port)?;
        fs::rename(p, &dest).map_err(DomainError::port)?;
        Ok(Some(BackupRecord {
            id: id.clone(),
            target_path: target.clone(),
            backup_path: dest,
        }))
    }

    fn restore(&self, record: &BackupRecord) -> Result<bool, DomainError> {
        if !record.backup_path.exists() {
            return Ok(false);
        }
        let p = &record.target_path.0;
        if p.is_symlink() || p.is_file() {
            fs::remove_file(p).map_err(DomainError::port)?;
        } else if p.is_dir() {
            fs::remove_dir_all(p).map_err(DomainError::port)?;
        }
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(DomainError::port)?;
        }
        fs::rename(&record.backup_path, p).map_err(DomainError::port)?;
        Ok(true)
    }

    fn prune_empty(&self, id: &NodeId) {
        let id_dir = RonfLayout::backup_dir(&self.repo_root).join(id.to_string());
        let empty = |p: &Path| {
            fs::read_dir(p)
                .map(|mut d| d.next().is_none())
                .unwrap_or(false)
        };
        if empty(&id_dir) {
            let _ = fs::remove_dir(&id_dir);
        }
        if let Some(backup_root) = id_dir.parent().filter(|p| empty(p)) {
            let _ = fs::remove_dir(backup_root);
        }
    }
}
