use crate::{
    config::{Config, Docs, Mod},
    ids::{NodeId, ProfileName},
    intent::Intent,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    ports::FsRead,
    state::StateSnapshot,
    status::EntryStatus,
};

pub struct ModStatus {
    pub mod_name: String,
    pub enabled: bool,
    pub entries: Vec<EntryRow>,
    pub opt: Vec<OptStatus>,
    pub docs: Option<Docs>,
}

pub struct OptStatus {
    pub name: String,
    pub entries: Vec<EntryRow>,
    pub enabled: bool,
}

pub struct EntryRow {
    pub source: String,
    pub target: String,
    pub status: EntryStatus,
}

/// Config 中已删除、但 state 仍有残留的节点
#[derive(Debug, Clone)]
pub struct StaleEntry {
    pub id: NodeId,
    pub entry_count: usize,
}

fn entry_row(
    source: &RepoPath,
    target: &SystemPath,
    id: &NodeId,
    enabled: bool,
    mode: SyncMode,
    state: &StateSnapshot,
    fs: &dyn FsRead,
) -> EntryRow {
    let target_key = target.to_string_lossy().to_string();
    let recorded = state.entry_hash(id, target).is_some();
    let status = if !enabled {
        EntryStatus::Disabled
    } else {
        let source_exists = fs.source_exists(source).unwrap_or(false);
        let parent_blocked = fs.target_parent_blocked(target).unwrap_or(false);
        match fs.target_state(target, source) {
            Err(_) => EntryStatus::Broken,
            Ok(observed) => crate::status::derive(
                enabled,
                source_exists,
                recorded,
                parent_blocked,
                &observed,
                mode,
            ),
        }
    };
    EntryRow {
        source: source.to_string_lossy().to_string(),
        target: target_key,
        status,
    }
}

impl ModStatus {
    pub fn from_mod(
        m: &Mod,
        config: &Config,
        intent: &Intent,
        state: &StateSnapshot,
        fs: &dyn FsRead,
    ) -> Self {
        let mod_id = NodeId::Mod(m.name.clone());
        let mod_enabled = intent.includes(&mod_id);
        ModStatus {
            mod_name: m.name.to_string(),
            enabled: mod_enabled,
            entries: m
                .entries
                .iter()
                .map(|e| {
                    entry_row(
                        &e.source,
                        &e.target,
                        &mod_id,
                        mod_enabled,
                        config.mode_for(e.mode, &mod_id),
                        state,
                        fs,
                    )
                })
                .collect(),
            opt: m
                .opts
                .values()
                .map(|o| {
                    let opt_id = NodeId::Opt(m.name.clone(), o.name.clone());
                    let enabled = intent.includes(&opt_id);
                    OptStatus {
                        name: o.name.to_string(),
                        enabled,
                        entries: o
                            .entries
                            .iter()
                            .map(|e| {
                                entry_row(
                                    &e.source,
                                    &e.target,
                                    &opt_id,
                                    enabled,
                                    config.mode_for(e.mode, &opt_id),
                                    state,
                                    fs,
                                )
                            })
                            .collect(),
                    }
                })
                .collect(),
            docs: m.docs.clone(),
        }
    }
}

#[derive(Debug)]
pub struct QueryService {
    config: Config,
}

impl QueryService {
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn replace_config(&mut self, config: Config) {
        self.config = config;
    }

    pub fn list(&self) -> impl Iterator<Item = &Mod> {
        self.config.mods()
    }

    pub fn profiles(&self) -> impl Iterator<Item = &crate::config::Profile> {
        self.config.profiles()
    }

    pub fn status(
        &self,
        intent: &Intent,
        state: &StateSnapshot,
        fs: &dyn FsRead,
    ) -> Vec<ModStatus> {
        self.config
            .mods()
            .map(|m| ModStatus::from_mod(m, &self.config, intent, state, fs))
            .collect()
    }

    pub fn stale(&self, state: &StateSnapshot) -> Vec<StaleEntry> {
        state
            .nodes
            .iter()
            .filter(|(_, n)| !n.entries.is_empty())
            .filter(|(id, _)| !self.config.node_exists(id))
            .map(|(id, n)| StaleEntry {
                id: id.clone(),
                entry_count: n.entries.len(),
            })
            .collect()
    }

    pub fn find_profile_mods(&self, name: &str) -> Vec<String> {
        self.config
            .profile(&ProfileName::from(name))
            .map(|p| p.mods.iter().map(|m| m.to_string()).collect())
            .unwrap_or_default()
    }

    pub fn list_profiles(&self) -> Vec<String> {
        self.config.profiles().map(|p| p.name.to_string()).collect()
    }
}
