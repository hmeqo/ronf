use std::collections::HashSet;

use crate::{
    config::{Config, Docs},
    decide::{Decision, Recorded, TargetState, decide},
    error::DomainError,
    ids::NodeId,
    intent::Intent,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    plan::{
        Annotation, DocsSnapshot, EntryRef, PlanAction, Selection, SelectionAction, SkipReason,
        Step, SyncPlan,
    },
    ports::FsRead,
    state::StateSnapshot,
};

pub struct Reconciler<'a> {
    config: &'a Config,
    state: &'a StateSnapshot,
    fs: &'a dyn FsRead,
}

impl<'a> Reconciler<'a> {
    pub fn new(config: &'a Config, state: &'a StateSnapshot, fs: &'a dyn FsRead) -> Self {
        Self { config, state, fs }
    }

    pub fn drift(&self, intent: &Intent) -> Result<SyncPlan, DomainError> {
        let mut actions = Vec::new();

        for id in intent.iter() {
            if !self.config.node_exists(id) {
                continue;
            }
            let config_entries = self.config.entries_with_owner(id)?;
            let state_record = self.state.nodes.get(id);
            let config_targets: HashSet<&SystemPath> =
                config_entries.iter().map(|(_, e)| &e.target).collect();

            let stale: Vec<SystemPath> = state_record
                .map(|r| {
                    r.entries
                        .keys()
                        .filter(|t| !config_targets.contains(t))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();

            for (owner, entry) in &config_entries {
                let mode = self.config.mode_for(entry.mode, owner);
                let entry_ref = EntryRef {
                    id: id.clone(),
                    source: entry.source.clone(),
                    target: entry.target.clone(),
                    mode,
                };
                // Report the conflict in the plan (visible Skip) instead of failing at create_dir_all.
                if let Ok(true) = self.fs.target_parent_blocked(&entry.target) {
                    let parent = entry
                        .target
                        .0
                        .parent()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    actions.push(PlanAction {
                        step: Step::Skip(SkipReason::Failed(format!(
                            "target parent {parent} is a file, remove it or rename to a directory"
                        ))),
                        entry: entry_ref,
                        annotation: Annotation::None,
                    });
                    continue;
                }

                let recorded_hash = state_record.and_then(|r| r.entries.get(&entry.target));
                let recorded_present = recorded_hash.is_some();
                if mode == SyncMode::Symlink {
                    match self.fs.source_exists(&entry.source) {
                        Ok(true) => {}
                        Ok(false) => {
                            actions.push(PlanAction {
                                step: Step::Skip(SkipReason::MissingSource),
                                entry: entry_ref,
                                annotation: Annotation::None,
                            });
                            continue;
                        }
                        Err(e) => {
                            actions.push(PlanAction {
                                step: Step::Skip(SkipReason::Failed(format!(
                                    "source read failed: {e}"
                                ))),
                                entry: entry_ref,
                                annotation: Annotation::None,
                            });
                            continue;
                        }
                    }
                }
                let observed = match self.fs.target_state(&entry.target, &entry.source) {
                    Ok(state) => state,
                    Err(e) => {
                        actions.push(PlanAction {
                            step: Step::Skip(SkipReason::Failed(format!(
                                "target check failed: {e}"
                            ))),
                            entry: entry_ref,
                            annotation: Annotation::None,
                        });
                        continue;
                    }
                };
                let recorded = match mode {
                    SyncMode::Symlink => {
                        if recorded_present {
                            Recorded::Match
                        } else {
                            Recorded::Absent
                        }
                    }
                    SyncMode::Copy => match self.fs.source_fingerprint(&entry.source) {
                        Ok(Some(source_hash)) => match recorded_hash {
                            Some(h) if *h == source_hash.0 => Recorded::Match,
                            Some(_) => Recorded::Mismatch,
                            None => Recorded::Absent,
                        },
                        Ok(None) => {
                            actions.push(PlanAction {
                                step: Step::Skip(SkipReason::MissingSource),
                                entry: entry_ref,
                                annotation: Annotation::None,
                            });
                            continue;
                        }
                        Err(e) => {
                            actions.push(PlanAction {
                                step: Step::Skip(SkipReason::Failed(format!(
                                    "source read failed: {e}"
                                ))),
                                entry: entry_ref,
                                annotation: Annotation::None,
                            });
                            continue;
                        }
                    },
                };
                let decision = decide(mode, recorded, &observed);
                let annotation = if matches!(decision, Decision::Link | Decision::Copy) {
                    if recorded != Recorded::Absent {
                        Annotation::Update
                    } else if matches!(observed, TargetState::File | TargetState::Dir) {
                        Annotation::Backup
                    } else {
                        Annotation::None
                    }
                } else {
                    Annotation::None
                };
                actions.push(PlanAction {
                    step: match decision {
                        Decision::Link => Step::Link,
                        Decision::Copy => Step::Copy,
                        Decision::UpToDate => Step::Skip(SkipReason::UpToDate),
                        Decision::Skip(reason) => Step::Skip(reason),
                    },
                    entry: entry_ref,
                    annotation,
                });
            }

            for stale_target in &stale {
                actions.push(PlanAction {
                    step: Step::Unlink,
                    entry: EntryRef {
                        id: id.clone(),
                        source: RepoPath(std::path::PathBuf::new()),
                        target: stale_target.clone(),
                        mode: self.config.mode_for(None, id),
                    },
                    annotation: Annotation::None,
                });
            }
        }

        for (record_id, record) in &self.state.nodes {
            if self.config.node_exists(record_id) && intent.includes(record_id) {
                continue;
            }

            for target in record.entries.keys() {
                let annotation = if self.state.backup(record_id, target).is_some() {
                    Annotation::Restore
                } else {
                    Annotation::None
                };
                actions.push(PlanAction {
                    step: Step::Remove,
                    entry: EntryRef {
                        id: record_id.clone(),
                        source: RepoPath(std::path::PathBuf::new()),
                        target: target.clone(),
                        mode: self.config.mode_for(None, record_id),
                    },
                    annotation,
                });
            }
        }

        let selections = self.compute_selections(intent);
        let docs = self.docs_diffs(intent);
        Ok(SyncPlan {
            actions,
            selections,
            docs,
        })
    }

    fn docs_diffs(&self, intent: &Intent) -> Vec<DocsSnapshot> {
        let mut diffs = Vec::new();
        for m in self.config.mods() {
            if !intent.includes(&NodeId::Mod(m.name.clone())) {
                continue;
            }
            let current = serialize_docs(m.docs.as_ref());
            if current.is_empty() {
                continue;
            }
            let cached = self.state.docs_record(&m.name).map(|d| d.content.clone());
            if cached.as_deref() != Some(current.as_str()) {
                diffs.push(DocsSnapshot {
                    mod_name: m.name.clone(),
                    current,
                    cached,
                });
            }
        }
        diffs
    }

    /// Enable 仅对 config 存在的节点；Disable 不过滤（清理残留 intent 也是选择变更）。
    fn compute_selections(&self, intent: &Intent) -> Vec<Selection> {
        let state_enabled = Intent::from_state(self.state);
        let mut selections = Vec::new();
        for id in intent.iter() {
            if !state_enabled.includes(id) && self.config.node_exists(id) {
                selections.push(Selection {
                    id: id.clone(),
                    action: SelectionAction::Enable,
                });
            }
        }
        for id in self.state.enabled.iter() {
            if !intent.includes(id) {
                selections.push(Selection {
                    id: id.clone(),
                    action: SelectionAction::Disable,
                });
            }
        }
        selections
    }
}

pub fn serialize_docs(docs: Option<&Docs>) -> String {
    match docs {
        Some(d) => {
            let mut out = String::new();
            for p in &d.packages {
                out.push_str(&format!("package: {}\n", p));
            }
            for n in &d.notes {
                out.push_str(&format!("note: {}\n", n));
            }
            out
        }
        None => String::new(),
    }
}
