use crate::{
    config::{Config, Docs},
    error::DomainError,
    ids::{NodeId, OptName},
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    query::ModStatus,
    status::EntryStatus,
};

#[derive(Debug, Clone)]
pub struct ModDetailView {
    pub id: NodeId,
    pub enabled: bool,
    pub groups: Vec<DetailGroup>,
    pub docs: Option<Docs>,
}

#[derive(Debug, Clone)]
pub struct DetailGroup {
    pub label: DetailLabel,
    pub entries: Vec<DetailEntry>,
}

#[derive(Debug, Clone)]
pub enum DetailLabel {
    Mod,
    Opt(OptName),
}

#[derive(Debug, Clone)]
pub struct DetailEntry {
    pub source: RepoPath,
    pub target: SystemPath,
    pub mode: SyncMode,
    pub status: EntryStatus,
}

pub fn build(
    statuses: &[ModStatus],
    config: &Config,
    id: &NodeId,
) -> Result<ModDetailView, DomainError> {
    let mod_name = id.mod_name();
    let m = config
        .mod_(mod_name)
        .ok_or_else(|| DomainError::NodeNotFound(mod_name.to_string()))?;
    let ms = statuses
        .iter()
        .find(|s| s.mod_name == mod_name.as_str())
        .ok_or_else(|| DomainError::NodeNotFound(id.to_string()))?;

    let enabled = match id {
        NodeId::Mod(_) => ms.enabled,
        NodeId::Opt(_, opt_name) => ms
            .opt
            .iter()
            .find(|o| o.name == opt_name.as_str())
            .map(|o| o.enabled)
            .unwrap_or(false),
    };
    let mut groups = Vec::new();
    match id {
        NodeId::Mod(_) => {
            if !m.entries.is_empty() {
                groups.push(DetailGroup {
                    label: DetailLabel::Mod,
                    entries: m
                        .entries
                        .iter()
                        .zip(&ms.entries)
                        .map(|(e, row)| DetailEntry {
                            source: e.source.clone(),
                            target: e.target.clone(),
                            mode: config.mode_for(e.mode, id),
                            status: row.status,
                        })
                        .collect(),
                });
            }
            for opt in m.opts.values().filter(|o| !o.entries.is_empty()) {
                let opt_id = NodeId::Opt(mod_name.clone(), opt.name.clone());
                let status = ms.opt.iter().find(|o| o.name == opt.name.as_str());
                groups.push(DetailGroup {
                    label: DetailLabel::Opt(opt.name.clone()),
                    entries: opt
                        .entries
                        .iter()
                        .zip(status.map(|s| s.entries.as_slice()).unwrap_or(&[]))
                        .map(|(e, row)| DetailEntry {
                            source: e.source.clone(),
                            target: e.target.clone(),
                            mode: config.mode_for(e.mode, &opt_id),
                            status: row.status,
                        })
                        .collect(),
                });
            }
        }
        NodeId::Opt(_, opt_name) => {
            let opt = config
                .opt(mod_name, opt_name)
                .ok_or_else(|| DomainError::NodeNotFound(id.to_string()))?;
            let status = ms.opt.iter().find(|o| o.name == opt_name.as_str());
            groups.push(DetailGroup {
                label: DetailLabel::Opt(opt_name.clone()),
                entries: opt
                    .entries
                    .iter()
                    .zip(status.map(|s| s.entries.as_slice()).unwrap_or(&[]))
                    .map(|(e, row)| DetailEntry {
                        source: e.source.clone(),
                        target: e.target.clone(),
                        mode: config.mode_for(e.mode, id),
                        status: row.status,
                    })
                    .collect(),
            });
        }
    }

    Ok(ModDetailView {
        id: id.clone(),
        enabled,
        groups,
        docs: ms.docs.clone(),
    })
}
