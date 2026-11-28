use super::common::ListFilter;
use crate::{
    config::Config,
    ids::{ModName, OptName},
    query::ModStatus,
    status::EntryStatus,
};

#[derive(Debug, Clone)]
pub struct ModListView {
    pub rows: Vec<ModListRow>,
}

#[derive(Debug, Clone)]
pub struct ModListRow {
    pub name: ModName,
    pub enabled: bool,
    pub status: EntryStatus,
    pub tags: Vec<String>,
    pub entry_count: usize,
    pub opts: Vec<ModListOpt>,
    /// Lowercased name/opt/entry text used by the TUI search filter.
    pub search_text: String,
}

#[derive(Debug, Clone)]
pub struct ModListOpt {
    pub name: OptName,
    pub status: EntryStatus,
    pub entry_count: usize,
    pub search_text: String,
}

pub fn build(statuses: &[ModStatus], config: &Config, filter: &ListFilter) -> ModListView {
    let profile_mods: Option<Vec<ModName>> = filter.profile.as_ref().map(|p| {
        config
            .profile(p)
            .map(|profile| profile.mods.clone())
            .unwrap_or_default()
    });
    let rows = statuses
        .iter()
        .filter(|s| {
            profile_mods
                .as_ref()
                .map(|mods| mods.iter().any(|m| m.as_str() == s.mod_name))
                .unwrap_or(true)
        })
        .filter(|s| !filter.installed_only || s.enabled)
        .map(|s| {
            let mod_name = ModName::from(s.mod_name.as_str());
            let tags = config
                .mod_(&mod_name)
                .map(|m| m.tags.clone())
                .unwrap_or_default();
            let status = EntryStatus::aggregate(
                s.entries
                    .iter()
                    .chain(s.opt.iter().flat_map(|o| o.entries.iter()))
                    .map(|e| e.status),
                s.enabled,
            );
            let mut search = s.mod_name.to_lowercase();
            for e in &s.entries {
                search.push(' ');
                search.push_str(&e.source.to_lowercase());
                search.push(' ');
                search.push_str(&e.target.to_lowercase());
            }
            let opts: Vec<ModListOpt> = s
                .opt
                .iter()
                .map(|o| {
                    let mut opt_search = o.name.to_lowercase();
                    for e in &o.entries {
                        opt_search.push(' ');
                        opt_search.push_str(&e.source.to_lowercase());
                        opt_search.push(' ');
                        opt_search.push_str(&e.target.to_lowercase());
                    }
                    search.push(' ');
                    search.push_str(&opt_search);
                    ModListOpt {
                        name: OptName::from(o.name.as_str()),
                        status: EntryStatus::aggregate(
                            o.entries.iter().map(|e| e.status),
                            o.enabled,
                        ),
                        entry_count: o.entries.len(),
                        search_text: opt_search,
                    }
                })
                .collect();
            ModListRow {
                name: mod_name,
                enabled: s.enabled,
                status,
                tags,
                entry_count: s.entries.len() + s.opt.iter().map(|o| o.entries.len()).sum::<usize>(),
                opts,
                search_text: search,
            }
        })
        .collect();
    ModListView { rows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::{EntryRow, ModStatus, OptStatus};

    fn entry(source: &str, target: &str, status: EntryStatus) -> EntryRow {
        EntryRow {
            source: source.into(),
            target: target.into(),
            status,
        }
    }

    fn status() -> ModStatus {
        ModStatus {
            mod_name: "kde".into(),
            enabled: true,
            entries: vec![entry(
                "data/mod.conf",
                "target/mod.conf",
                EntryStatus::Synced,
            )],
            opt: vec![
                OptStatus {
                    name: "base".into(),
                    enabled: true,
                    entries: vec![entry(
                        "data/base.conf",
                        "target/base.conf",
                        EntryStatus::Pending,
                    )],
                },
                OptStatus {
                    name: "konsole".into(),
                    enabled: false,
                    entries: vec![entry(
                        "data/konsole.conf",
                        "target/konsole.conf",
                        EntryStatus::Disabled,
                    )],
                },
            ],
            docs: None,
        }
    }

    #[test]
    fn build_aggregates_status_and_indexes_search_text() {
        let filter = ListFilter {
            profile: None,
            installed_only: false,
        };
        let view = build(&[status()], &Config::default(), &filter);
        let row = &view.rows[0];

        assert_eq!(row.status, EntryStatus::Pending);
        assert_eq!(row.entry_count, 3);
        assert_eq!(row.opts[0].status, EntryStatus::Pending);
        assert_eq!(
            row.opts[1].status,
            EntryStatus::Disabled,
            "a disabled opt under an enabled mod must stay Disabled"
        );
        assert!(row.search_text.contains("kde"));
        assert!(row.search_text.contains("data/base.conf"));
        assert!(row.search_text.contains("target/konsole.conf"));
        assert!(row.opts[1].search_text.contains("konsole"));
        assert!(row.opts[1].search_text.contains("data/konsole.conf"));
        assert!(row.opts[1].search_text.contains("target/konsole.conf"));
    }
}
