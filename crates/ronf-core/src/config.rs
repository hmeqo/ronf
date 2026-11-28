use std::collections::BTreeMap;

use super::{
    error::DomainError,
    ids::{ModName, NodeId, OptName, ProfileName},
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
};

#[derive(Debug, Clone)]
pub struct Docs {
    pub packages: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub source: RepoPath,
    pub target: SystemPath,
    pub mode: Option<SyncMode>,
}

#[derive(Debug, Clone)]
pub struct Opt {
    pub name: OptName,
    pub entries: Vec<Entry>,
    pub mode: Option<SyncMode>,
}

#[derive(Debug, Clone)]
pub struct Mod {
    pub name: ModName,
    pub entries: Vec<Entry>,
    pub mode: Option<SyncMode>,
    pub tags: Vec<String>,
    pub docs: Option<Docs>,
    pub opts: BTreeMap<OptName, Opt>,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: ProfileName,
    pub mods: Vec<ModName>,
}

/// Parsed and validated `ronf.toml`.
#[derive(Debug, Clone, Default)]
pub struct Config {
    mods: BTreeMap<ModName, Mod>,
    profiles: BTreeMap<ProfileName, Profile>,
}

impl Config {
    pub fn new(mods: BTreeMap<ModName, Mod>, profiles: BTreeMap<ProfileName, Profile>) -> Self {
        Self { mods, profiles }
    }

    pub fn mod_(&self, name: &ModName) -> Option<&Mod> {
        self.mods.get(name)
    }

    pub fn opt(&self, m: &ModName, o: &OptName) -> Option<&Opt> {
        self.mods.get(m).and_then(|m| m.opts.get(o))
    }

    pub fn node_exists(&self, id: &NodeId) -> bool {
        match id {
            NodeId::Mod(m) => self.mods.contains_key(m),
            NodeId::Opt(m, o) => self.opt(m, o).is_some(),
        }
    }

    pub fn leaves(&self, id: &NodeId) -> Result<Vec<NodeId>, DomainError> {
        match id {
            NodeId::Mod(mn) => match self.mods.get(mn) {
                Some(m) if m.opts.is_empty() => Ok(vec![id.clone()]),
                Some(m) => Ok(m
                    .opts
                    .keys()
                    .map(|o| NodeId::Opt(mn.clone(), o.clone()))
                    .collect()),
                None => Err(DomainError::NodeNotFound(mn.to_string())),
            },
            NodeId::Opt(mn, on) => {
                if self.opt(mn, on).is_some() {
                    Ok(vec![id.clone()])
                } else {
                    Err(DomainError::NodeNotFound(format!("{mn}.{on}")))
                }
            }
        }
    }

    pub fn mode_for(&self, entry_mode: Option<SyncMode>, id: &NodeId) -> SyncMode {
        let node_mode = self.mods.get(id.mod_name()).map(|m| match id {
            NodeId::Mod(_) => m.mode,
            NodeId::Opt(_, on) => m.opts.get(on).and_then(|o| o.mode).or(m.mode),
        });
        entry_mode
            .or(node_mode.flatten())
            .unwrap_or(SyncMode::Symlink)
    }

    /// Entries governed by `id` with the node that owns each entry's mode chain.
    pub fn entries_with_owner(&self, id: &NodeId) -> Result<Vec<(NodeId, &Entry)>, DomainError> {
        match id {
            NodeId::Mod(mn) => match self.mods.get(mn) {
                Some(m) => {
                    let mut all: Vec<(NodeId, &Entry)> =
                        m.entries.iter().map(|entry| (id.clone(), entry)).collect();
                    for (on, o) in &m.opts {
                        let opt_id = NodeId::Opt(mn.clone(), on.clone());
                        all.extend(o.entries.iter().map(|entry| (opt_id.clone(), entry)));
                    }
                    Ok(all)
                }
                None => Err(DomainError::NodeNotFound(mn.to_string())),
            },
            NodeId::Opt(mn, on) => match self.opt(mn, on) {
                Some(o) => Ok(o.entries.iter().map(|entry| (id.clone(), entry)).collect()),
                None => Err(DomainError::NodeNotFound(format!("{mn}.{on}"))),
            },
        }
    }

    pub fn mods(&self) -> impl Iterator<Item = &Mod> {
        self.mods.values()
    }

    pub fn mod_names(&self) -> impl Iterator<Item = &ModName> {
        self.mods.keys()
    }

    pub fn profiles(&self) -> impl Iterator<Item = &Profile> {
        self.profiles.values()
    }

    pub fn profile(&self, name: &ProfileName) -> Option<&Profile> {
        self.profiles.get(name)
    }

    pub fn into_parts(self) -> (BTreeMap<ModName, Mod>, BTreeMap<ProfileName, Profile>) {
        (self.mods, self.profiles)
    }
}
