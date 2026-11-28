use std::{collections::BTreeMap, path::PathBuf};

use ronf_core::{
    config::{Docs, Entry, Mod, Opt, Profile},
    error::DomainError,
    ids::{ModName, OptName, ProfileName},
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
};

use super::raw::*;

pub(super) fn parse_mode(s: &str) -> Result<SyncMode, DomainError> {
    match s {
        "symlink" => Ok(SyncMode::Symlink),
        "copy" => Ok(SyncMode::Copy),
        other => Err(DomainError::InvalidMode(other.to_string())),
    }
}

pub(super) fn parse_mods(
    raw: BTreeMap<String, RawMod>,
) -> Result<BTreeMap<ModName, Mod>, DomainError> {
    raw.into_iter()
        .map(|(name, raw)| {
            let name = ModName::parse(&name).map_err(DomainError::ConfigInvalid)?;
            let entries = parse_entries(raw.entries.unwrap_or_default())?;
            let mode = match raw.mode.as_deref() {
                Some(s) => Some(parse_mode(s)?),
                None => None,
            };
            let opts = raw
                .opt
                .unwrap_or_default()
                .into_iter()
                .map(|(on, ro)| {
                    let on = OptName::parse(&on).map_err(DomainError::ConfigInvalid)?;
                    let mode = match ro.mode.as_deref() {
                        Some(s) => Some(parse_mode(s)?),
                        None => None,
                    };
                    Ok((
                        on.clone(),
                        Opt {
                            name: on,
                            entries: parse_entries(ro.entries.unwrap_or_default())?,
                            mode,
                        },
                    ))
                })
                .collect::<Result<BTreeMap<_, _>, DomainError>>()?;
            Ok((
                name.clone(),
                Mod {
                    name,
                    entries,
                    mode,
                    tags: raw.tags.unwrap_or_default(),
                    docs: raw.docs.map(|d| Docs {
                        packages: d.packages.unwrap_or_default(),
                        notes: d.notes.unwrap_or_default(),
                    }),
                    opts,
                },
            ))
        })
        .collect()
}

pub(super) fn parse_profiles(
    raw: BTreeMap<String, RawProfile>,
) -> Result<BTreeMap<ProfileName, Profile>, DomainError> {
    raw.into_iter()
        .map(|(name, rp)| {
            let name = ProfileName::parse(&name).map_err(DomainError::ConfigInvalid)?;
            let mods = rp
                .mods
                .unwrap_or_default()
                .into_iter()
                .map(|m| ModName::parse(&m).map_err(DomainError::ConfigInvalid))
                .collect::<Result<Vec<_>, _>>()?;
            Ok((name.clone(), Profile { name, mods }))
        })
        .collect()
}

pub(super) fn parse_entries(raw: Vec<RawEntry>) -> Result<Vec<Entry>, DomainError> {
    raw.into_iter()
        .map(|e| {
            let target = shellexpand::full(&e.target)
                .map(|s| s.into_owned())
                .map_err(|err| DomainError::Expand(err.to_string()))?;
            Ok(Entry {
                source: RepoPath(PathBuf::from(e.source)),
                target: SystemPath(PathBuf::from(target)),
                mode: match e.mode.as_deref() {
                    Some(s) => Some(parse_mode(s)?),
                    None => None,
                },
            })
        })
        .collect()
}
