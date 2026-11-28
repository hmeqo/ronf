use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use ronf_core::{
    SyncService,
    config::{Config, Docs, Mod},
    ids::{ModName, NodeId},
    intent::Intent,
    state::{DocsRecord, StateSnapshot},
};
use ronf_testkit::{InMemoryFs, InMemoryState};

fn config(mods: Vec<Mod>) -> Config {
    Config::new(
        mods.into_iter().map(|m| (m.name.clone(), m)).collect(),
        BTreeMap::new(),
    )
}

fn empty_mod(name: &str) -> Mod {
    Mod {
        name: ModName::from(name),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: None,
        opts: BTreeMap::new(),
    }
}

fn docs_mod(name: &str, notes: &[&str]) -> Mod {
    Mod {
        name: ModName::from(name),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: Some(Docs {
            packages: vec![],
            notes: notes.iter().map(|s| s.to_string()).collect(),
        }),
        opts: BTreeMap::new(),
    }
}

fn service(state: StateSnapshot) -> (SyncService, InMemoryState) {
    let store = InMemoryState::new(state);
    let fs = Arc::new(InMemoryFs::new());
    let svc = SyncService::new(
        Box::new(store.clone()),
        store.saved(),
        fs.clone(),
        fs.clone(),
        fs,
    );
    (svc, store)
}

#[test]
fn disabling_empty_node_persists_intent_change() {
    let state = StateSnapshot {
        enabled: BTreeSet::from([NodeId::Mod(ModName::from("empty"))]),
        ..Default::default()
    };
    let (mut svc, store) = service(state);
    let config = config(vec![empty_mod("empty")]);
    let report = svc.apply_intent(&Intent::default(), &config).unwrap();
    assert!(report.intent_changed, "enabled→empty 应报告 intent 变化");
    assert!(report.actions.is_empty(), "空节点禁用无文件动作");
    assert!(svc.state().enabled.is_empty(), "state.enabled 应为空");
    assert!(store.saved().enabled.is_empty(), "保存的 enabled 应为空");
    assert_eq!(store.saves(), 1);
}

#[test]
fn no_intent_change_skips_write() {
    let state = StateSnapshot {
        enabled: BTreeSet::from([NodeId::Mod(ModName::from("empty"))]),
        ..Default::default()
    };
    let (mut svc, store) = service(state.clone());
    let config = config(vec![empty_mod("empty")]);
    let report = svc
        .apply_intent(&Intent::from_state(&state), &config)
        .unwrap();
    assert!(!report.intent_changed, "intent 与 state 相同，应无变化");
    assert!(report.actions.is_empty());
    assert_eq!(store.saves(), 0, "无变化不应写盘");
}

#[test]
fn disable_prunes_stale_docs_cache() {
    let stale = |name: &str| DocsRecord {
        mod_name: ModName::from(name),
        content: format!("note: stale {name}"),
    };
    let state = StateSnapshot {
        docs_cache: vec![stale("fish"), stale("kitty"), stale("gone")],
        ..Default::default()
    };
    let (mut svc, store) = service(state);
    let config = config(vec![
        docs_mod("fish", &["exec fish to reload"]),
        docs_mod("kitty", &["restart kitty to apply"]),
    ]);
    let report = svc.apply_intent(&Intent::default(), &config).unwrap();
    assert!(!report.intent_changed, "enabled 已空，无 intent 变化");
    assert!(
        svc.state().docs_cache.is_empty(),
        "全 uninstall 后 docs_cache 必须清空: {:?}",
        svc.state().docs_cache
    );
    assert!(store.saved().docs_cache.is_empty());

    let intent = Intent::from_ids([NodeId::Mod(ModName::from("kitty"))]);
    svc.apply_intent(&intent, &config).unwrap();
    assert_eq!(
        svc.state()
            .docs_cache
            .iter()
            .map(|d| d.mod_name.as_str())
            .collect::<Vec<_>>(),
        vec!["kitty"]
    );
    let kitty = svc
        .state()
        .docs_record(&ModName::from("kitty"))
        .expect("kitty 记录应存在");
    assert!(kitty.content.contains("restart kitty to apply"));
}
