//! 测试共享工具：InMemory FS 假适配器（只读端口 + 写入/备份桩）。
//!
//! Reconciler 只依赖 `FsRead`，因此 drift 单测在类型上就不具备写能力。

use std::{cell::RefCell, collections::HashMap, path::PathBuf, sync::Mutex};

use ronf_core::{
    decide::TargetState,
    error::DomainError,
    ids::NodeId,
    paths::{RepoPath, SystemPath},
    ports::{BackupStore, FsRead, FsWrite, SourceFingerprint},
    state::BackupRecord,
};

#[derive(Debug, Clone)]
pub enum FsEntry {
    File { content: String },
    Symlink { target: PathBuf },
}

pub fn fake_hash(content: &str) -> String {
    format!("h:{}", content)
}

#[derive(Debug, Default)]
pub struct InMemoryFs {
    entries: Mutex<HashMap<PathBuf, FsEntry>>,
}

impl InMemoryFs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put_source(&self, rel: &str, content: &str) {
        self.entries.lock().unwrap().insert(
            PathBuf::from(rel),
            FsEntry::File {
                content: content.into(),
            },
        );
    }

    pub fn put_file(&self, path: &str, content: &str) {
        self.entries.lock().unwrap().insert(
            PathBuf::from(path),
            FsEntry::File {
                content: content.into(),
            },
        );
    }

    pub fn put_symlink(&self, path: &str, target: &str) {
        self.entries.lock().unwrap().insert(
            PathBuf::from(path),
            FsEntry::Symlink {
                target: PathBuf::from(target),
            },
        );
    }
}

impl FsRead for InMemoryFs {
    fn source_fingerprint(
        &self,
        path: &RepoPath,
    ) -> Result<Option<SourceFingerprint>, DomainError> {
        match self.entries.lock().unwrap().get(&path.0) {
            Some(FsEntry::File { content }) => Ok(Some(SourceFingerprint(fake_hash(content)))),
            Some(FsEntry::Symlink { .. }) => Ok(Some(SourceFingerprint(fake_hash("symlink")))),
            None => Ok(None),
        }
    }

    fn source_exists(&self, path: &RepoPath) -> Result<bool, DomainError> {
        Ok(self.entries.lock().unwrap().contains_key(&path.0))
    }

    fn target_state(
        &self,
        target: &SystemPath,
        source: &RepoPath,
    ) -> Result<TargetState, DomainError> {
        Ok(match self.entries.lock().unwrap().get(&target.0) {
            Some(FsEntry::File { .. }) => TargetState::File,
            Some(FsEntry::Symlink { target: dest }) => TargetState::Symlink {
                points_to_source: dest == &source.0,
            },
            None => TargetState::Missing,
        })
    }

    fn target_parent_blocked(&self, target: &SystemPath) -> Result<bool, DomainError> {
        let Some(parent) = target.0.parent() else {
            return Ok(false);
        };
        Ok(matches!(
            self.entries.lock().unwrap().get(parent),
            Some(FsEntry::File { .. })
        ))
    }
}

impl FsWrite for InMemoryFs {
    fn create_link(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        self.entries.lock().unwrap().insert(
            target.0.clone(),
            FsEntry::Symlink {
                target: source.0.clone(),
            },
        );
        Ok(())
    }

    fn copy_tree(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        let mut entries = self.entries.lock().unwrap();
        let entry = entries.get(&source.0).cloned().ok_or_else(|| {
            DomainError::ConfigInvalid(format!(
                "InMemoryFs copy_tree: source {} is not a file",
                source.0.display()
            ))
        })?;
        entries.insert(target.0.clone(), entry);
        Ok(())
    }

    fn remove(&self, target: &SystemPath) -> Result<(), DomainError> {
        self.entries.lock().unwrap().remove(&target.0);
        Ok(())
    }

    fn prune_empty_dirs(&self, _start: &SystemPath) {}

    fn adopt(&self, target: &SystemPath, source: &RepoPath) -> Result<bool, DomainError> {
        let Some(entry) = self.entries.lock().unwrap().remove(&target.0) else {
            return Ok(false);
        };
        self.entries.lock().unwrap().insert(source.0.clone(), entry);
        Ok(true)
    }

    fn restore_adopted(&self, source: &RepoPath, target: &SystemPath) -> Result<(), DomainError> {
        if let Some(entry) = self.entries.lock().unwrap().remove(&source.0) {
            self.entries.lock().unwrap().insert(target.0.clone(), entry);
        }
        Ok(())
    }
}

impl BackupStore for InMemoryFs {
    fn backup(
        &self,
        id: &NodeId,
        target: &SystemPath,
    ) -> Result<Option<BackupRecord>, DomainError> {
        match self.entries.lock().unwrap().get(&target.0).cloned() {
            None => Ok(None),
            Some(FsEntry::Symlink { .. }) => {
                self.entries.lock().unwrap().remove(&target.0);
                Ok(None)
            }
            Some(entry) => {
                let dest = PathBuf::from(".ronf/backup")
                    .join(id.to_string())
                    .join(target.0.file_name().unwrap_or_default());
                self.entries.lock().unwrap().remove(&target.0);
                self.entries.lock().unwrap().insert(dest.clone(), entry);
                Ok(Some(BackupRecord {
                    id: id.clone(),
                    target_path: target.clone(),
                    backup_path: dest,
                }))
            }
        }
    }

    fn restore(&self, record: &BackupRecord) -> Result<bool, DomainError> {
        let Some(entry) = self.entries.lock().unwrap().remove(&record.backup_path) else {
            return Ok(false);
        };
        self.entries
            .lock()
            .unwrap()
            .insert(record.target_path.0.clone(), entry);
        Ok(true)
    }

    fn prune_empty(&self, _id: &NodeId) {}
}

// ---- state stub ---------------------------------------------------------

use std::{cell::Cell, rc::Rc};

use ronf_core::{ports::StateStore, state::StateSnapshot};

#[derive(Debug, Clone, Default)]
pub struct InMemoryState {
    snapshot: Rc<RefCell<StateSnapshot>>,
    saves: Rc<Cell<usize>>,
}

impl InMemoryState {
    pub fn new(snapshot: StateSnapshot) -> Self {
        Self {
            snapshot: Rc::new(RefCell::new(snapshot)),
            saves: Rc::new(Cell::new(0)),
        }
    }

    pub fn saved(&self) -> StateSnapshot {
        self.snapshot.borrow().clone()
    }

    pub fn saves(&self) -> usize {
        self.saves.get()
    }
}

impl StateStore for InMemoryState {
    fn load(&mut self) -> Result<StateSnapshot, DomainError> {
        Ok(self.snapshot.borrow().clone())
    }

    fn save(&mut self, state: &StateSnapshot) -> Result<(), DomainError> {
        *self.snapshot.borrow_mut() = state.clone();
        self.saves.set(self.saves.get() + 1);
        Ok(())
    }
}
