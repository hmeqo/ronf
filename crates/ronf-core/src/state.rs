use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use super::{
    ids::{ModName, NodeId},
    paths::SystemPath,
};

pub type EntryHash = String;

/// Machine-written sync facts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateSnapshot {
    pub enabled: BTreeSet<NodeId>,
    pub nodes: BTreeMap<NodeId, NodeRecord>,
    pub docs_cache: Vec<DocsRecord>,
    pub backups: Vec<BackupRecord>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NodeRecord {
    pub entries: BTreeMap<SystemPath, EntryHash>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DocsRecord {
    pub mod_name: ModName,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BackupRecord {
    pub id: NodeId,
    pub target_path: SystemPath,
    pub backup_path: PathBuf,
}

impl StateSnapshot {
    pub fn entry_hash(&self, id: &NodeId, target: &SystemPath) -> Option<&str> {
        self.nodes
            .get(id)
            .and_then(|r| r.entries.get(target))
            .map(|e| e.as_str())
    }

    pub fn docs_record(&self, mod_name: &ModName) -> Option<&DocsRecord> {
        self.docs_cache.iter().find(|d| &d.mod_name == mod_name)
    }

    pub fn backup(&self, id: &NodeId, target: &SystemPath) -> Option<&BackupRecord> {
        self.backups
            .iter()
            .find(|b| &b.id == id && &b.target_path == target)
    }

    pub fn take_backup(&mut self, id: &NodeId, target: &SystemPath) -> Option<BackupRecord> {
        let idx = self
            .backups
            .iter()
            .position(|b| &b.id == id && &b.target_path == target)?;
        Some(self.backups.remove(idx))
    }

    pub fn upsert_node_record(&mut self, id: &NodeId) -> &mut NodeRecord {
        self.nodes.entry(id.clone()).or_default()
    }

    pub fn remove_entry(&mut self, id: &NodeId, target: &SystemPath) {
        if let Some(record) = self.nodes.get_mut(id) {
            record.entries.remove(target);
        }
    }
}
