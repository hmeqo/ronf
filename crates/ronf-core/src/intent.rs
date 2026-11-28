use std::collections::BTreeSet;

use super::{ids::NodeId, state::StateSnapshot};

/// The set of nodes the user wants enabled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Intent {
    enabled: BTreeSet<NodeId>,
}

impl Intent {
    pub fn from_ids(ids: impl IntoIterator<Item = NodeId>) -> Self {
        Self {
            enabled: ids.into_iter().collect(),
        }
    }

    pub fn from_state(state: &StateSnapshot) -> Self {
        Self::from_ids(state.enabled.iter().cloned())
    }

    pub fn as_set(&self) -> &BTreeSet<NodeId> {
        &self.enabled
    }

    pub fn iter(&self) -> impl Iterator<Item = &NodeId> {
        self.enabled.iter()
    }

    pub fn with(&mut self, id: &NodeId) {
        if !self.covers(id) {
            self.enabled.insert(id.clone());
        }
    }

    pub fn without(&mut self, id: &NodeId) {
        self.enabled
            .retain(|e| e != id && !covers(id, e) && !covers(e, id));
    }

    pub fn union(&mut self, ids: impl IntoIterator<Item = NodeId>) {
        for id in ids {
            self.with(&id);
        }
    }

    pub fn covers(&self, id: &NodeId) -> bool {
        self.enabled.contains(id) || self.enabled.iter().any(|e| covers(e, id))
    }

    pub fn includes(&self, id: &NodeId) -> bool {
        match id {
            NodeId::Mod(mn) => self
                .enabled
                .iter()
                .any(|e| e == id || matches!(e, NodeId::Opt(m, _) if m == mn)),
            NodeId::Opt(_, _) => self.covers(id),
        }
    }
}

fn covers(enabled: &NodeId, target: &NodeId) -> bool {
    match (enabled, target) {
        (NodeId::Mod(mn), NodeId::Opt(tmn, _)) => mn == tmn,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ModName, OptName};

    #[test]
    fn without_removes_a_covering_mod() {
        let mut intent = Intent::from_ids([NodeId::Mod(ModName::from("kde"))]);
        intent.without(&NodeId::Opt(ModName::from("kde"), OptName::from("base")));
        assert!(!intent.covers(&NodeId::Opt(ModName::from("kde"), OptName::from("base"))));
        assert!(intent.as_set().is_empty());
    }
}
