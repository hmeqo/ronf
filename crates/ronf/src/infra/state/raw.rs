use std::collections::BTreeMap;

use ronf_core::ids::NodeId;
use serde::{Deserialize, Serialize};

pub(super) const SCHEMA_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Default)]
pub(super) struct Raw {
    pub(super) schema_version: u32,
    #[serde(default)]
    pub(super) enabled: Vec<NodeId>,
    #[serde(default)]
    pub(super) nodes: Vec<RawNode>,
    #[serde(default)]
    pub(super) docs_cache: Vec<RawDocs>,
    #[serde(default)]
    pub(super) backups: Vec<RawBackup>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct RawNode {
    pub(super) id: NodeId,
    #[serde(default)]
    pub(super) entries: BTreeMap<String, RawHash>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct RawHash {
    pub(super) hash: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct RawDocs {
    pub(super) mod_name: String,
    pub(super) content: String,
}

#[derive(Serialize, Deserialize)]
pub(super) struct RawBackup {
    pub(super) id: NodeId,
    pub(super) target_path: String,
    pub(super) backup_path: String,
}
