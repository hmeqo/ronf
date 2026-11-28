use crate::{
    plan::{Annotation, PlanAction, SkipReason, Step, SyncPlan},
    ports::{BackupStore, FsRead, FsWrite},
    report::{ActionResult, Outcome},
    state::StateSnapshot,
};

pub struct SyncExecutor<'a> {
    pub(super) state: &'a mut StateSnapshot,
    pub(super) fs_read: &'a dyn FsRead,
    pub(super) fs_write: &'a dyn FsWrite,
    pub(super) backup: &'a dyn BackupStore,
}

impl<'a> SyncExecutor<'a> {
    pub fn new(
        state: &'a mut StateSnapshot,
        fs_read: &'a dyn FsRead,
        fs_write: &'a dyn FsWrite,
        backup: &'a dyn BackupStore,
    ) -> Self {
        Self {
            state,
            fs_read,
            fs_write,
            backup,
        }
    }

    pub fn run(&mut self, plan: &SyncPlan) -> Vec<ActionResult> {
        let mut results = self.execute_actions(plan);
        self.record_sync_state(&mut results);
        self.prune_empty_records();
        results
    }

    pub(super) fn execute_actions(&mut self, plan: &SyncPlan) -> Vec<ActionResult> {
        plan.actions
            .iter()
            .map(|action| ActionResult {
                entry: action.entry.clone(),
                outcome: self.execute(action),
            })
            .collect()
    }

    pub(super) fn execute(&mut self, action: &PlanAction) -> Outcome {
        let entry = &action.entry;
        match &action.step {
            Step::Link => {
                let backup = match self.prepare_target(entry, action.annotation) {
                    Ok(b) => b,
                    Err(e) => return Outcome::Failed(format!("backup failed: {e}")),
                };
                match self.fs_write.create_link(&entry.source, &entry.target) {
                    Ok(()) => Outcome::Linked,
                    Err(e) => self.fail_with_rollback(backup, e, "link"),
                }
            }
            Step::Copy => {
                let backup = match self.prepare_target(entry, action.annotation) {
                    Ok(b) => b,
                    Err(e) => return Outcome::Failed(format!("backup failed: {e}")),
                };
                match self.fs_write.copy_tree(&entry.source, &entry.target) {
                    Ok(()) => Outcome::Copied,
                    Err(e) => self.fail_with_rollback(backup, e, "copy"),
                }
            }
            Step::Unlink => {
                let out = self
                    .fs_write
                    .remove(&entry.target)
                    .map(|_| Outcome::Unlinked)
                    .unwrap_or_else(|e| Outcome::Failed(e.to_string()));
                if matches!(out, Outcome::Unlinked) {
                    self.fs_write.prune_empty_dirs(&entry.target);
                    self.state
                        .backups
                        .retain(|b| !(b.id == entry.id && b.target_path == entry.target));
                }
                out
            }
            Step::Remove => {
                let out = if action.annotation == Annotation::Restore {
                    self.restore_backup(&entry.id, &entry.target)
                } else {
                    self.fs_write
                        .remove(&entry.target)
                        .map(|_| Outcome::Removed)
                        .unwrap_or_else(|e| Outcome::Failed(e.to_string()))
                };
                if matches!(out, Outcome::Restored | Outcome::Removed) {
                    self.fs_write.prune_empty_dirs(&entry.target);
                    self.backup.prune_empty(&entry.id);
                }
                out
            }
            Step::Skip(reason) => match reason {
                SkipReason::UpToDate => Outcome::AlreadySynced,
                SkipReason::MissingSource => Outcome::Skipped("source missing".into()),
                SkipReason::Failed(s) => Outcome::Failed(s.clone()),
            },
        }
    }
}
