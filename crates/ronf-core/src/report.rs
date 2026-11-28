use super::{ids::ModName, plan::EntryRef};

#[derive(Debug, Clone)]
pub struct SyncReport {
    pub actions: Vec<ActionResult>,
    pub intent_changed: bool,
    pub docs_diffs: Vec<DocsDiff>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ActionResult {
    pub entry: EntryRef,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, strum::Display, strum::IntoStaticStr)]
pub enum Outcome {
    #[strum(serialize = "linked")]
    Linked,
    #[strum(serialize = "copied")]
    Copied,
    #[strum(serialize = "unlinked")]
    Unlinked,
    #[strum(serialize = "removed")]
    Removed,
    #[strum(serialize = "restored from backup")]
    Restored,
    #[strum(serialize = "up to date")]
    AlreadySynced,
    #[strum(to_string = "skipped: {0}")]
    Skipped(String),
    #[strum(to_string = "failed: {0}")]
    Failed(String),
}

impl Outcome {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Skipped(_) => "skipped",
            Self::Failed(_) => "failed",
            other => other.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DocsDiff {
    pub mod_name: ModName,
    pub is_new: bool,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub kind: DiffKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Add,
    Remove,
    Context,
}
