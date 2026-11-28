use std::collections::BTreeMap;

use super::common::ChangeKind;
use crate::{
    ids::{ModName, NodeId, OptName},
    plan::{Annotation, EntryRef, SelectionAction, SkipReason, Step, SyncPlan},
    report::DocsDiff,
};

#[derive(Debug, Clone)]
pub struct PlanView {
    pub groups: Vec<PlanGroup>,
    pub docs: Vec<DocsDiff>,
}

#[derive(Debug, Clone)]
pub struct PlanGroup {
    pub name: ModName,
    pub kind: ChangeKind,
    pub entry_count: usize,
    pub actions: Vec<PlanRow>,
    pub parts: Vec<PlanPart>,
}

#[derive(Debug, Clone)]
pub struct PlanPart {
    pub name: OptName,
    pub kind: ChangeKind,
    pub actions: Vec<PlanRow>,
}

#[derive(Debug, Clone)]
pub struct PlanRow {
    pub entry: EntryRef,
    pub step: Step,
    pub annotation: Annotation,
}

struct PartAcc {
    kind: ChangeKind,
    actions: Vec<PlanRow>,
}

struct GroupAcc {
    kind: ChangeKind,
    entry_count: usize,
    actions: Vec<PlanRow>,
    parts: BTreeMap<OptName, PartAcc>,
}

pub(crate) fn build(plan: &SyncPlan, docs: Vec<DocsDiff>) -> PlanView {
    fn raise(current: &mut ChangeKind, next: ChangeKind) {
        if next.priority() > current.priority() {
            *current = next;
        }
    }
    fn kind_of(action: Option<SelectionAction>) -> ChangeKind {
        match action {
            Some(SelectionAction::Enable) => ChangeKind::Install,
            Some(SelectionAction::Disable) => ChangeKind::Uninstall,
            None => ChangeKind::Sync,
        }
    }

    let selection = |id: &NodeId| {
        plan.selections
            .iter()
            .find(|s| &s.id == id)
            .map(|s| s.action)
    };

    let mut groups: BTreeMap<ModName, GroupAcc> = BTreeMap::new();
    for action in &plan.actions {
        if matches!(action.step, Step::Skip(SkipReason::UpToDate)) {
            continue;
        }
        let mod_name = action.entry.id.mod_name().clone();
        let kind = kind_of(selection(&action.entry.id));
        let group = groups.entry(mod_name).or_insert_with(|| GroupAcc {
            kind: ChangeKind::Sync,
            entry_count: 0,
            actions: Vec::new(),
            parts: BTreeMap::new(),
        });
        raise(&mut group.kind, kind);
        group.entry_count += 1;
        let row = PlanRow {
            entry: action.entry.clone(),
            step: action.step.clone(),
            annotation: action.annotation,
        };
        match &action.entry.id {
            NodeId::Mod(_) => group.actions.push(row),
            NodeId::Opt(_, opt) => {
                let part = group.parts.entry(opt.clone()).or_insert_with(|| PartAcc {
                    kind: ChangeKind::Sync,
                    actions: Vec::new(),
                });
                raise(&mut part.kind, kind);
                part.actions.push(row);
            }
        }
    }

    // A pure selection change (empty mod) is still a visible change.
    for entry in &plan.selections {
        let mod_name = entry.id.mod_name().clone();
        let kind = kind_of(Some(entry.action));
        let group = groups.entry(mod_name).or_insert_with(|| GroupAcc {
            kind: ChangeKind::Sync,
            entry_count: 0,
            actions: Vec::new(),
            parts: BTreeMap::new(),
        });
        raise(&mut group.kind, kind);
        if let NodeId::Opt(_, opt) = &entry.id {
            let part = group.parts.entry(opt.clone()).or_insert_with(|| PartAcc {
                kind: ChangeKind::Sync,
                actions: Vec::new(),
            });
            raise(&mut part.kind, kind);
        }
    }

    let groups = groups
        .into_iter()
        .map(|(name, group)| PlanGroup {
            name,
            kind: group.kind,
            entry_count: group.entry_count,
            actions: group.actions,
            parts: group
                .parts
                .into_iter()
                .map(|(name, part)| PlanPart {
                    name,
                    kind: part.kind,
                    actions: part.actions,
                })
                .collect(),
        })
        .collect();
    PlanView { groups, docs }
}
