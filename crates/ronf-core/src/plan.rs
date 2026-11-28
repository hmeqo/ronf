use super::{
    ids::{ModName, NodeId},
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
};

#[derive(Debug, Clone)]
pub struct SyncPlan {
    pub actions: Vec<PlanAction>,
    pub selections: Vec<Selection>,
    pub docs: Vec<DocsSnapshot>,
}

/// Raw docs inputs for the display diff (`service/docs.rs`).
#[derive(Debug, Clone)]
pub struct DocsSnapshot {
    pub mod_name: ModName,
    pub current: String,
    pub cached: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PlanAction {
    pub step: Step,
    pub entry: EntryRef,
    pub annotation: Annotation,
}

#[derive(Debug, Clone)]
pub enum Step {
    Link,
    Copy,
    Unlink,
    Remove,
    Skip(SkipReason),
}

/// Executor behaviour attached at planning time; never recomputed during execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Annotation {
    None,
    Update,
    Backup,
    Restore,
}

#[derive(Debug, Clone)]
pub struct EntryRef {
    pub id: NodeId,
    pub source: RepoPath,
    pub target: SystemPath,
    pub mode: SyncMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionAction {
    Enable,
    Disable,
}

impl SelectionAction {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Enable => "install",
            Self::Disable => "uninstall",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub id: NodeId,
    pub action: SelectionAction,
}

#[derive(Debug, Clone, PartialEq, Eq, strum::Display)]
pub enum SkipReason {
    #[strum(to_string = "up to date")]
    UpToDate,
    #[strum(to_string = "source missing")]
    MissingSource,
    #[strum(to_string = "failed: {0}")]
    Failed(String),
}
