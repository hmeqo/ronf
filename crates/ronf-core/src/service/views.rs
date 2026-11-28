use std::collections::BTreeSet;

use super::facade::RonfSvc;
use crate::{
    ids::{NodeId, ProfileName},
    intent::Intent,
    plan::SyncPlan,
    query::ModStatus,
    report::SyncReport,
};

impl RonfSvc {
    pub fn statuses(&self, intent: &Intent) -> Vec<ModStatus> {
        self.query
            .status(intent, self.sync.state(), self.sync.fs_read())
    }

    pub fn stale(&self) -> Vec<crate::view::StaleView> {
        self.query
            .stale(self.sync.state())
            .into_iter()
            .map(|s| crate::view::StaleView {
                id: s.id,
                entry_count: s.entry_count,
            })
            .collect()
    }

    pub fn list_view(
        &self,
        intent: &Intent,
        filter: &crate::view::ListFilter,
    ) -> crate::view::ModListView {
        let statuses = self.statuses(intent);
        crate::view::list::build(&statuses, self.query.config(), filter)
    }

    pub fn mod_detail(
        &self,
        id: &NodeId,
        intent: &Intent,
    ) -> anyhow::Result<crate::view::ModDetailView> {
        let statuses = self.statuses(intent);
        Ok(crate::view::detail::build(
            &statuses,
            self.query.config(),
            id,
        )?)
    }

    pub fn docs_preview(&self, plan: &SyncPlan) -> Vec<crate::report::DocsDiff> {
        super::docs::preview(&plan.docs)
    }

    pub fn plan_view(&self, plan: &SyncPlan) -> crate::view::PlanView {
        crate::view::plan::build(plan, self.docs_preview(plan))
    }

    pub fn report_view(&self, report: &SyncReport) -> crate::view::ReportView {
        crate::view::report::build(report)
    }

    pub fn find_profile_mods(&self, name: &str) -> Vec<String> {
        self.query.find_profile_mods(name)
    }

    pub fn list_profiles(&self) -> Vec<String> {
        self.query.list_profiles()
    }

    pub fn active_profile(&self, intent: &Intent) -> Option<ProfileName> {
        let leaf_set = |ids: Vec<NodeId>| -> BTreeSet<NodeId> {
            ids.into_iter()
                .filter_map(|id| self.query.config().leaves(&id).ok())
                .flatten()
                .collect()
        };
        let intent_set = leaf_set(intent.iter().cloned().collect());
        self.query.config().profiles().find_map(|profile| {
            let leaves: BTreeSet<NodeId> = profile
                .mods
                .iter()
                .filter_map(|m| self.query.config().leaves(&NodeId::Mod(m.clone())).ok())
                .flatten()
                .collect();
            (leaves == intent_set).then(|| profile.name.clone())
        })
    }

    pub fn installable_mods(&self) -> Vec<crate::ids::ModName> {
        let intent = self.current_intent();
        self.query
            .config()
            .mods()
            .filter(|m| !intent.includes(&NodeId::Mod(m.name.clone())))
            .map(|m| m.name.clone())
            .collect()
    }

    pub fn installed_mods(&self) -> Vec<crate::ids::ModName> {
        let intent = self.current_intent();
        self.query
            .config()
            .mods()
            .filter(|m| intent.includes(&NodeId::Mod(m.name.clone())))
            .map(|m| m.name.clone())
            .collect()
    }
}
