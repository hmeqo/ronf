use anyhow::Result;

use super::facade::{AdoptReport, ProfileApply, RemoveReport, RonfSvc};
use crate::{
    config::Entry,
    ids::{ModName, NodeId, OptName, ProfileName},
    report::Outcome,
};

impl RonfSvc {
    pub fn add_entry(
        &mut self,
        mod_name: &ModName,
        part_name: Option<&OptName>,
        entry: &Entry,
    ) -> Result<()> {
        self.config_repo.add_entry(mod_name, part_name, entry)?;
        Ok(())
    }

    pub fn adopt(
        &mut self,
        mod_name: &ModName,
        part_name: Option<&OptName>,
        entry: &Entry,
    ) -> Result<AdoptReport> {
        if part_name.is_none()
            && self
                .query
                .config()
                .mod_(mod_name)
                .map(|m| !m.opts.is_empty())
                .unwrap_or(false)
        {
            anyhow::bail!(
                "cannot add a mod-level entry to a mod with opts; use -n {mod_name}.<opt>"
            );
        }
        let moved = self.sync.fs_write().adopt(&entry.target, &entry.source)?;
        if let Err(e) = self.config_repo.add_entry(mod_name, part_name, entry) {
            if !moved {
                return Err(e.into());
            }
            return match self
                .sync
                .fs_write()
                .restore_adopted(&entry.source, &entry.target)
            {
                Ok(()) => Err(e.into()),
                Err(rollback) => Err(anyhow::anyhow!(
                    "declaration failed: {e}; rollback failed: {rollback}"
                )),
            };
        }
        let config = self.config_repo.load()?;
        self.query.replace_config(config);
        let id = match part_name {
            Some(opt) => NodeId::Opt(mod_name.clone(), opt.clone()),
            None => NodeId::Mod(mod_name.clone()),
        };
        let mut intent = self.current_intent();
        for leaf in self.query.config().leaves(&id)? {
            intent.with(&leaf);
        }
        self.apply_intent(&intent)?;
        Ok(AdoptReport {
            moved,
            mode: self.query.config().mode_for(entry.mode, &id),
        })
    }

    pub fn remove_node(&mut self, id: &NodeId) -> Result<RemoveReport> {
        if !self.query.config().node_exists(id) {
            anyhow::bail!("no such mod or opt: {id}");
        }
        let mut intent = self.current_intent();
        intent.without(id);
        let report = self.apply_intent(&intent)?;
        self.config_repo.remove_node(id)?;
        let config = self.config_repo.load()?;
        self.query.replace_config(config);
        self.sync.remove_state_node(id)?;
        let removed = report
            .actions
            .iter()
            .filter(|a| matches!(a.outcome, Outcome::Removed))
            .count();
        let restored = report
            .actions
            .iter()
            .filter(|a| matches!(a.outcome, Outcome::Restored))
            .count();
        let failed = report
            .actions
            .iter()
            .filter(|a| matches!(a.outcome, Outcome::Failed(_)))
            .count();
        Ok(RemoveReport {
            removed,
            restored,
            failed,
        })
    }

    pub fn apply_profile(
        &mut self,
        name: &ProfileName,
        mode: ProfileApply,
    ) -> Result<crate::report::SyncReport> {
        let profile = self
            .query
            .config()
            .profile(name)
            .ok_or_else(|| anyhow::anyhow!("profile '{name}' not found in ronf.toml"))?;
        anyhow::ensure!(
            !profile.mods.is_empty(),
            "profile '{name}' has no mods; add at least one before applying it"
        );
        let mut leaves = Vec::new();
        for m in &profile.mods {
            leaves.extend(self.query.config().leaves(&NodeId::Mod(m.clone()))?);
        }
        let intent = match mode {
            ProfileApply::Replace => crate::intent::Intent::from_ids(leaves),
            ProfileApply::Add => {
                let mut intent = self.current_intent();
                intent.union(leaves);
                intent
            }
        };
        self.apply_intent(&intent)
    }

    pub fn add_profile(&mut self, name: &ProfileName, mods: &[ModName]) -> Result<()> {
        self.config_repo.upsert_profile(name, mods)?;
        Ok(())
    }

    pub fn remove_profile(&mut self, name: &ProfileName) -> Result<()> {
        self.config_repo.remove_profile(name)?;
        Ok(())
    }
}
