use std::collections::HashSet;

use crate::{
    config::Config,
    ids::NodeId,
    intent::Intent,
    state::{DocsRecord, StateSnapshot},
};

pub fn project_enabled(state: &mut StateSnapshot, intent: &Intent) -> bool {
    if state.enabled == *intent.as_set() {
        return false;
    }
    state.enabled = intent.as_set().clone();
    true
}

/// docs_cache 只保留「config 声明 docs 且被 intent 覆盖」的 mod。
pub fn save_docs_cache(state: &mut StateSnapshot, intent: &Intent, config: &Config) {
    let live: HashSet<&str> = config
        .mods()
        .filter(|m| intent.includes(&NodeId::Mod(m.name.clone())))
        .filter(|m| !crate::reconciler::serialize_docs(m.docs.as_ref()).is_empty())
        .map(|m| m.name.as_str())
        .collect();
    for m in config.mods() {
        if !live.contains(m.name.as_str()) {
            continue;
        }
        let current = crate::reconciler::serialize_docs(m.docs.as_ref());
        if current.is_empty() {
            continue;
        }
        match state.docs_cache.iter_mut().find(|d| d.mod_name == m.name) {
            Some(c) => {
                c.content = current;
            }
            None => state.docs_cache.push(DocsRecord {
                mod_name: m.name.clone(),
                content: current,
            }),
        }
    }
    state
        .docs_cache
        .retain(|d| live.contains(d.mod_name.as_str()));
}

pub fn collect_notes(config: &Config, intent: &Intent) -> Vec<String> {
    config
        .mods()
        .filter(|m| intent.includes(&NodeId::Mod(m.name.clone())))
        .filter_map(|m| m.docs.as_ref())
        .flat_map(|d| d.notes.clone())
        .collect()
}
