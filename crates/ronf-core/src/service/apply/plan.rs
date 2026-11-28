use crate::{
    config::Config,
    error::DomainError,
    intent::Intent,
    plan::SyncPlan,
    ports::{FsRead, StateStore},
    service::docs,
    state::StateSnapshot,
};

/// Linear apply transaction. Each phase consumes `self`, so plan-before-execute and
/// execute-before-commit are enforced by the compiler.
pub(crate) struct ApplySession<'a> {
    intent: &'a Intent,
    config: &'a Config,
    state: &'a mut StateSnapshot,
    store: &'a mut dyn StateStore,
    before: StateSnapshot,
}

impl<'a> ApplySession<'a> {
    pub(crate) fn begin(
        intent: &'a Intent,
        config: &'a Config,
        state: &'a mut StateSnapshot,
        store: &'a mut dyn StateStore,
    ) -> Self {
        let before = state.clone();
        Self {
            intent,
            config,
            state,
            store,
            before,
        }
    }

    pub(crate) fn plan(self, fs: &dyn FsRead) -> Result<ApplyPlanned<'a>, DomainError> {
        let plan =
            crate::reconciler::Reconciler::new(self.config, self.state, fs).drift(self.intent)?;
        let docs = docs::preview(&plan.docs);
        Ok(ApplyPlanned {
            intent: self.intent,
            config: self.config,
            state: self.state,
            store: self.store,
            before: self.before,
            plan,
            docs,
        })
    }
}

pub(crate) struct ApplyPlanned<'a> {
    pub(super) intent: &'a Intent,
    pub(super) config: &'a Config,
    pub(super) state: &'a mut StateSnapshot,
    pub(super) store: &'a mut dyn StateStore,
    pub(super) before: StateSnapshot,
    pub(super) plan: SyncPlan,
    pub(super) docs: Vec<crate::report::DocsDiff>,
}
