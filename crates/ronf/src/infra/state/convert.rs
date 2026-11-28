use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

use ronf_core::{
    error::DomainError,
    ids::ModName,
    paths::SystemPath,
    state::{BackupRecord, DocsRecord, NodeRecord, StateSnapshot},
};

use super::raw::*;

pub(super) fn to_snapshot(raw: Raw) -> Result<StateSnapshot, DomainError> {
    if raw.schema_version != SCHEMA_VERSION {
        return Err(DomainError::StateVersion {
            found: raw.schema_version,
            supported: SCHEMA_VERSION,
        });
    }
    let enabled = raw.enabled.into_iter().collect::<BTreeSet<_>>();
    let nodes = raw
        .nodes
        .into_iter()
        .map(|n| {
            let entries = n
                .entries
                .into_iter()
                .map(|(k, v)| (SystemPath(PathBuf::from(k)), v.hash))
                .collect();
            (n.id, NodeRecord { entries })
        })
        .collect::<BTreeMap<_, _>>();
    let mut docs_cache = raw
        .docs_cache
        .into_iter()
        .map(|d| {
            let mod_name = ModName::parse(&d.mod_name).map_err(DomainError::ConfigInvalid)?;
            Ok(DocsRecord {
                mod_name,
                content: d.content,
            })
        })
        .collect::<Result<Vec<_>, DomainError>>()?;
    docs_cache.sort_by(|a, b| a.mod_name.cmp(&b.mod_name));
    let mut backups = raw
        .backups
        .into_iter()
        .map(|b| BackupRecord {
            id: b.id,
            target_path: SystemPath(PathBuf::from(b.target_path)),
            backup_path: PathBuf::from(b.backup_path),
        })
        .collect::<Vec<_>>();
    backups.sort_by(|a, b| (&a.id, &a.target_path).cmp(&(&b.id, &b.target_path)));
    Ok(StateSnapshot {
        enabled,
        nodes,
        docs_cache,
        backups,
    })
}

pub(super) fn to_raw(snapshot: &StateSnapshot) -> Raw {
    Raw {
        schema_version: SCHEMA_VERSION,
        enabled: snapshot.enabled.iter().cloned().collect(),
        nodes: snapshot
            .nodes
            .iter()
            .map(|(id, n)| RawNode {
                id: id.clone(),
                entries: n
                    .entries
                    .iter()
                    .map(|(k, v)| (k.to_string_lossy().to_string(), RawHash { hash: v.clone() }))
                    .collect(),
            })
            .collect(),
        docs_cache: {
            let mut docs: Vec<_> = snapshot
                .docs_cache
                .iter()
                .map(|d| RawDocs {
                    mod_name: d.mod_name.to_string(),
                    content: d.content.clone(),
                })
                .collect();
            docs.sort_by(|a, b| a.mod_name.cmp(&b.mod_name));
            docs
        },
        backups: {
            let mut backups: Vec<_> = snapshot
                .backups
                .iter()
                .map(|b| RawBackup {
                    id: b.id.clone(),
                    target_path: b.target_path.to_string_lossy().to_string(),
                    backup_path: b.backup_path.to_string_lossy().to_string(),
                })
                .collect();
            backups.sort_by(|a, b| {
                (a.id.to_string(), a.target_path.clone())
                    .cmp(&(b.id.to_string(), b.target_path.clone()))
            });
            backups
        },
    }
}
