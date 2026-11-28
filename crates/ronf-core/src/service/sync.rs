use std::sync::Arc;

use anyhow::Result;

use super::apply::ApplySession;
use crate::{
    config::Config,
    ids::NodeId,
    intent::Intent,
    plan::SyncPlan,
    ports::{BackupStore, FsRead, FsWrite, StateStore},
    reconciler::Reconciler,
    report::{ActionResult, SyncReport},
    state::StateSnapshot,
};

pub struct SyncService {
    state: StateSnapshot,
    state_store: Box<dyn StateStore>,
    fs_read: Arc<dyn FsRead>,
    fs_write: Arc<dyn FsWrite>,
    backup: Arc<dyn BackupStore>,
}

impl SyncService {
    pub fn new(
        state_store: Box<dyn StateStore>,
        state: StateSnapshot,
        fs_read: Arc<dyn FsRead>,
        fs_write: Arc<dyn FsWrite>,
        backup: Arc<dyn BackupStore>,
    ) -> Self {
        Self {
            state,
            state_store,
            fs_read,
            fs_write,
            backup,
        }
    }

    pub fn state(&self) -> &StateSnapshot {
        &self.state
    }

    pub fn fs_read(&self) -> &dyn FsRead {
        self.fs_read.as_ref()
    }

    pub fn fs_write(&self) -> &dyn FsWrite {
        self.fs_write.as_ref()
    }

    pub fn reload_state(&mut self) -> Result<()> {
        self.state = self.state_store.load()?;
        Ok(())
    }

    pub fn current_intent(&self) -> Intent {
        Intent::from_state(&self.state)
    }

    pub fn remove_state_node(&mut self, id: &NodeId) -> Result<()> {
        self.state.nodes.retain(|key, _| key != id);
        let mod_name = id.mod_name();
        self.state.docs_cache.retain(|d| &d.mod_name != mod_name);
        self.state.enabled.retain(|enabled| enabled != id);
        self.state_store.save(&self.state)?;
        Ok(())
    }

    pub fn enable_node(&mut self, id: &NodeId, config: &Config) -> Result<Vec<ActionResult>> {
        let mut intent = self.current_intent();
        for expanded in config.leaves(id)? {
            intent.with(&expanded);
        }
        let report = self.apply_intent(&intent, config)?;
        Ok(report.actions)
    }

    pub fn disable_node(&mut self, id: &NodeId, config: &Config) -> Result<Vec<ActionResult>> {
        let mut intent = self.current_intent();
        for expanded in config.leaves(id)? {
            intent.without(&expanded);
        }
        let report = self.apply_intent(&intent, config)?;
        Ok(report.actions)
    }

    pub fn drift_plan(&self, intent: &Intent, config: &Config) -> Result<SyncPlan> {
        Ok(Reconciler::new(config, &self.state, self.fs_read.as_ref()).drift(intent)?)
    }

    /// 始终无条件走完整提交（不设动作门），由脏检查决定是否写盘。
    pub fn apply_intent(&mut self, intent: &Intent, config: &Config) -> Result<SyncReport> {
        let Self {
            state,
            state_store,
            fs_read,
            fs_write,
            backup,
        } = self;
        let planned = ApplySession::begin(intent, config, state, state_store.as_mut())
            .plan(fs_read.as_ref())?;
        let report = planned
            .execute(fs_read.as_ref(), fs_write.as_ref(), backup.as_ref())
            .commit()?;
        Ok(report)
    }
}
