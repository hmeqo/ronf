use std::{sync::Arc, time::SystemTime};

use anyhow::Result;

use super::sync::SyncService;
use crate::{
    config::{Config, Mod, Profile},
    ids::NodeId,
    intent::Intent,
    plan::SyncPlan,
    ports::{BackupStore, ConfigRepo, ConfigWatch, FsRead, FsWrite, StateStore},
    query::QueryService,
    report::{ActionResult, SyncReport},
    state::StateSnapshot,
};

#[derive(Debug, Clone, Copy)]
pub enum ProfileApply {
    Replace,
    Add,
}

#[derive(Debug, Clone, Copy)]
pub struct RemoveReport {
    pub removed: usize,
    pub restored: usize,
    pub failed: usize,
}

pub struct AdoptReport {
    pub moved: bool,
    pub mode: crate::mode::SyncMode,
}

pub struct RonfSvc {
    pub(super) config_repo: Box<dyn ConfigRepo>,
    pub(super) sync: SyncService,
    pub(super) query: QueryService,
    pub(super) watch: Box<dyn ConfigWatch>,
    pub(super) config_mtime: Option<SystemTime>,
}

impl RonfSvc {
    pub fn new(
        config_repo: Box<dyn ConfigRepo>,
        mut state_store: Box<dyn StateStore>,
        fs_read: Arc<dyn FsRead>,
        fs_write: Arc<dyn FsWrite>,
        backup: Arc<dyn BackupStore>,
        watch: Box<dyn ConfigWatch>,
    ) -> Result<Self> {
        let config = config_repo.load()?;
        let state = state_store.load()?;
        let config_mtime = watch.modified()?;
        let sync = SyncService::new(state_store, state, fs_read, fs_write, backup);
        Ok(Self {
            config_repo,
            sync,
            query: QueryService::new(config),
            watch,
            config_mtime,
        })
    }

    /// TUI 长会话感知外部配置修改：mtime 变化即重载 config + state。
    pub fn reload_if_changed(&mut self) -> Result<bool> {
        let mtime = self.watch.modified()?;
        if mtime == self.config_mtime {
            return Ok(false);
        }
        let config = self.config_repo.load()?;
        self.query.replace_config(config);
        self.sync.reload_state()?;
        self.config_mtime = mtime;
        Ok(true)
    }

    pub fn config(&self) -> &Config {
        self.query.config()
    }

    pub fn mods(&self) -> impl Iterator<Item = &Mod> {
        self.query.list()
    }

    pub fn profiles(&self) -> impl Iterator<Item = &Profile> {
        self.query.profiles()
    }

    pub fn state(&self) -> &StateSnapshot {
        self.sync.state()
    }

    pub fn current_intent(&self) -> Intent {
        self.sync.current_intent()
    }

    pub fn drift_plan(&self, intent: &Intent) -> anyhow::Result<SyncPlan> {
        self.sync.drift_plan(intent, self.query.config())
    }

    pub fn apply_intent(&mut self, intent: &Intent) -> anyhow::Result<SyncReport> {
        self.sync.apply_intent(intent, self.query.config())
    }

    pub fn enable_node(&mut self, id: &NodeId) -> anyhow::Result<Vec<ActionResult>> {
        self.sync.enable_node(id, self.query.config())
    }

    pub fn disable_node(&mut self, id: &NodeId) -> anyhow::Result<Vec<ActionResult>> {
        self.sync.disable_node(id, self.query.config())
    }
}
