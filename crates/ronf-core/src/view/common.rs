use crate::{
    ids::{NodeId, ProfileName},
    query::ModStatus,
    status::EntryStatus,
};

#[derive(Debug, Clone)]
pub struct ListFilter {
    pub profile: Option<ProfileName>,
    pub installed_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Install,
    Uninstall,
    Sync,
}

impl ChangeKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Uninstall => "uninstall",
            Self::Sync => "sync",
        }
    }

    pub fn priority(&self) -> u8 {
        match self {
            Self::Install => 3,
            Self::Uninstall => 2,
            Self::Sync => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Counts {
    pub synced: usize,
    pub to_sync: usize,
    pub stale: usize,
}

pub fn counts(statuses: &[ModStatus], stale: usize) -> Counts {
    let mut counts = Counts {
        stale,
        ..Counts::default()
    };
    for status in statuses.iter().flat_map(|s| {
        s.entries
            .iter()
            .chain(s.opt.iter().flat_map(|o| o.entries.iter()))
    }) {
        match status.status {
            EntryStatus::Synced => counts.synced += 1,
            EntryStatus::Pending => counts.to_sync += 1,
            _ => {}
        }
    }
    counts
}

#[derive(Debug, Clone)]
pub struct StaleView {
    pub id: NodeId,
    pub entry_count: usize,
}
