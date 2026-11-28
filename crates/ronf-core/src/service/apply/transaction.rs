use super::{commit, executor::SyncExecutor, plan::ApplyPlanned};
use crate::{
    config::Config,
    error::DomainError,
    intent::Intent,
    ports::{BackupStore, FsRead, FsWrite, StateStore},
    report::{ActionResult, DocsDiff, SyncReport},
    state::StateSnapshot,
};

pub(crate) struct ApplyExecuted<'a> {
    pub(super) intent: &'a Intent,
    pub(super) config: &'a Config,
    pub(super) state: &'a mut StateSnapshot,
    pub(super) store: &'a mut dyn StateStore,
    pub(super) before: StateSnapshot,
    pub(super) results: Vec<ActionResult>,
    pub(super) docs: Vec<DocsDiff>,
    pub(super) notes: Vec<String>,
}

impl<'a> ApplyPlanned<'a> {
    pub(crate) fn execute(
        self,
        fs_read: &dyn FsRead,
        fs_write: &dyn FsWrite,
        backup: &dyn BackupStore,
    ) -> ApplyExecuted<'a> {
        let results = SyncExecutor::new(self.state, fs_read, fs_write, backup).run(&self.plan);
        let notes = commit::collect_notes(self.config, self.intent);
        ApplyExecuted {
            intent: self.intent,
            config: self.config,
            state: self.state,
            store: self.store,
            before: self.before,
            results,
            docs: self.docs,
            notes,
        }
    }
}

impl ApplyExecuted<'_> {
    pub(crate) fn commit(self) -> Result<SyncReport, DomainError> {
        let intent_changed = commit::project_enabled(self.state, self.intent);
        commit::save_docs_cache(self.state, self.intent, self.config);
        if self.state != &self.before {
            self.store.save(self.state)?;
        }
        Ok(SyncReport {
            actions: self.results,
            intent_changed,
            docs_diffs: self.docs,
            notes: self.notes,
        })
    }
}
