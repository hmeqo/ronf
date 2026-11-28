//! Reconciler::drift 决策规则单测——四源汇流（Config+Intent+State+FS）纯内存验证。
//!
//! 使用 InMemoryFs 假适配器，不依赖真实 unix symlink / TempDir 布局。

use std::path::PathBuf;

use ronf_core::{
    config::{Config, Entry, Mod, Opt},
    ids::{ModName, NodeId, OptName},
    intent::Intent,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    plan::{Annotation, Selection, SelectionAction, SkipReason, Step},
    reconciler::Reconciler,
    state::{NodeRecord, StateSnapshot},
};
use ronf_testkit::{InMemoryFs, fake_hash};

fn entry(source: &str, target: &str, mode: Option<SyncMode>) -> Entry {
    Entry {
        source: RepoPath(PathBuf::from(source)),
        target: SystemPath(PathBuf::from(target)),
        mode,
    }
}

fn mod_ent(name: &str, entries: Vec<Entry>) -> Mod {
    Mod {
        name: ModName::from(name),
        entries,
        mode: None,
        tags: vec![],
        docs: None,
        opts: std::collections::BTreeMap::new(),
    }
}

fn config_from(mods: &[Mod]) -> Config {
    Config::new(
        mods.iter().cloned().map(|m| (m.name.clone(), m)).collect(),
        std::collections::BTreeMap::new(),
    )
}

fn state_with(id: NodeId, target: &str, hash: &str) -> StateSnapshot {
    StateSnapshot {
        nodes: std::collections::BTreeMap::from([(
            id,
            NodeRecord {
                entries: std::collections::BTreeMap::from([(
                    SystemPath(PathBuf::from(target)),
                    hash.to_string(),
                )]),
            },
        )]),
        ..Default::default()
    }
}

fn drift(
    mods: &[Mod],
    state: &StateSnapshot,
    fs: &InMemoryFs,
    intent: &Intent,
) -> Vec<ronf_core::plan::PlanAction> {
    let config = config_from(mods);
    Reconciler::new(&config, state, fs)
        .drift(intent)
        .expect("drift must not fail")
        .actions
}

#[test]
fn first_sync_links_when_source_exists() {
    let fs = InMemoryFs::new();
    fs.put_source("data/kitty.conf", "font_size=14");
    let m = mod_ent(
        "kitty",
        vec![entry("data/kitty.conf", "target/kitty.conf", None)],
    );
    let state = StateSnapshot::default();
    let intent = Intent::from_ids([NodeId::Mod("kitty".into())]);

    let actions = drift(&[m], &state, &fs, &intent);
    assert_eq!(actions.len(), 1);
    assert!(matches!(actions[0].step, Step::Link));
}

#[test]
fn copy_mode_yields_copy_action() {
    let fs = InMemoryFs::new();
    fs.put_source("data/test.conf", "k=v");
    let m = mod_ent(
        "app",
        vec![entry(
            "data/test.conf",
            "target/test.conf",
            Some(SyncMode::Copy),
        )],
    );
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);

    let actions = drift(&[m], &StateSnapshot::default(), &fs, &intent);
    assert!(matches!(actions[0].step, Step::Copy));
}

#[test]
fn uptodate_when_hash_matches_and_target_ok() {
    let fs = InMemoryFs::new();
    fs.put_source("data/kitty.conf", "font_size=14");
    fs.put_symlink("target/kitty.conf", "data/kitty.conf");
    let m = mod_ent(
        "kitty",
        vec![entry(
            "data/kitty.conf",
            "target/kitty.conf",
            Some(SyncMode::Symlink),
        )],
    );
    let state = state_with(
        NodeId::Mod("kitty".into()),
        "target/kitty.conf",
        &fake_hash("font_size=14"),
    );
    let intent = Intent::from_ids([NodeId::Mod("kitty".into())]);

    let actions = drift(&[m], &state, &fs, &intent);
    assert_eq!(actions.len(), 1);
    assert!(matches!(actions[0].step, Step::Skip(SkipReason::UpToDate)));
}

#[test]
fn missing_source_is_skipped_explicitly() {
    let fs = InMemoryFs::new();
    let m = mod_ent(
        "kitty",
        vec![entry("data/kitty.conf", "target/kitty.conf", None)],
    );
    let intent = Intent::from_ids([NodeId::Mod("kitty".into())]);

    let actions = drift(&[m], &StateSnapshot::default(), &fs, &intent);
    assert_eq!(actions.len(), 1);
    assert!(matches!(
        actions[0].step,
        Step::Skip(SkipReason::MissingSource)
    ));
}

#[test]
fn recorded_real_file_in_symlink_slot_is_blocked() {
    let fs = InMemoryFs::new();
    fs.put_source("data/kitty.conf", "font_size=14");
    fs.put_file("target/kitty.conf", "user file");
    let m = mod_ent(
        "kitty",
        vec![entry(
            "data/kitty.conf",
            "target/kitty.conf",
            Some(SyncMode::Symlink),
        )],
    );
    let state = state_with(
        NodeId::Mod("kitty".into()),
        "target/kitty.conf",
        &fake_hash("font_size=14"),
    );
    let intent = Intent::from_ids([NodeId::Mod("kitty".into())]);

    let actions = drift(&[m], &state, &fs, &intent);
    match &actions[0].step {
        Step::Skip(SkipReason::Failed(msg)) => {
            assert!(msg.contains("file in a symlink slot"), "got: {msg}")
        }
        other => panic!("expected a visible skip, got {other:#?}"),
    }
}

#[test]
fn config_entry_removed_yields_unlink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/kitty.conf", "font_size=14");
    let m = mod_ent(
        "kitty",
        vec![entry("data/kitty.conf", "target/kitty.conf", None)],
    );
    let mut state = state_with(
        NodeId::Mod("kitty".into()),
        "target/kitty.conf",
        &fake_hash("font_size=14"),
    );
    state
        .nodes
        .get_mut(&NodeId::Mod(ModName::from("kitty")))
        .unwrap()
        .entries
        .insert(SystemPath(PathBuf::from("target/old.conf")), "h:old".into());
    let intent = Intent::from_ids([NodeId::Mod("kitty".into())]);

    let actions = drift(&[m], &state, &fs, &intent);
    let unlinks: Vec<_> = actions
        .iter()
        .filter(|a| matches!(a.step, Step::Unlink))
        .collect();
    assert_eq!(
        unlinks.len(),
        1,
        "stale state target should unlink, got {actions:#?}"
    );
}

#[test]
fn config_removed_mod_yields_remove() {
    let fs = InMemoryFs::new();
    let state = state_with(NodeId::Mod("gone".into()), "target/gone.conf", "h:x");
    let intent = Intent::from_ids([NodeId::Mod("gone".into())]);

    let actions = drift(&[], &state, &fs, &intent);
    assert_eq!(actions.len(), 1);
    assert!(matches!(actions[0].step, Step::Remove));
}

#[test]
fn disabled_but_recorded_target_is_removed() {
    let fs = InMemoryFs::new();
    let m = mod_ent(
        "kitty",
        vec![entry("data/kitty.conf", "target/kitty.conf", None)],
    );
    let state = state_with(NodeId::Mod("kitty".into()), "target/kitty.conf", "h:x");
    let intent = Intent::from_ids([]);

    let actions = drift(&[m], &state, &fs, &intent);
    assert!(matches!(actions[0].step, Step::Remove));
}

#[test]
fn mod_with_opt_tracks_opt_leaf() {
    let fs = InMemoryFs::new();
    fs.put_source("data/kde/kdeglobals", "kdeglobals");
    fs.put_source("data/kde/kwinrc", "kwinrc");
    let base = Opt {
        name: OptName::from("base"),
        entries: vec![
            entry("data/kde/kdeglobals", "target/kdeglobals", None),
            entry("data/kde/kwinrc", "target/kwinrc", None),
        ],
        mode: None,
    };
    let m = Mod {
        name: ModName::from("kde"),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: None,
        opts: std::collections::BTreeMap::from([(OptName::from("base"), base)]),
    };
    // intent 存 Mod（covers 传播到 Opt 叶子）
    let intent = Intent::from_ids([NodeId::Mod(ModName::from("kde"))]);

    let actions = drift(&[m], &StateSnapshot::default(), &fs, &intent);
    assert_eq!(
        actions.len(),
        2,
        "both opt entries should link, got {actions:#?}"
    );
    assert!(actions.iter().all(|a| matches!(a.step, Step::Link)));
}

#[test]
fn parent_path_blocked_yields_skip_with_reason() {
    let fs = InMemoryFs::new();
    fs.put_source("data/nvim/init.lua", "lua");
    fs.put_file("target/nvim", "i-am-a-file");
    let m = mod_ent(
        "nvim",
        vec![entry("data/nvim/init.lua", "target/nvim/init.lua", None)],
    );
    let intent = Intent::from_ids([NodeId::Mod("nvim".into())]);

    let actions = drift(&[m], &StateSnapshot::default(), &fs, &intent);
    assert_eq!(actions.len(), 1, "expected one skip, got {actions:#?}");
    match &actions[0].step {
        Step::Skip(SkipReason::Failed(msg)) => {
            assert!(
                msg.contains("is a file"),
                "reason should name the conflict, got: {msg}"
            );
        }
        other => panic!("expected Skip(Failed), got {other:?}"),
    }
}

#[test]
fn parent_path_blocked_does_not_affect_other_entries() {
    let fs = InMemoryFs::new();
    fs.put_source("data/a.conf", "a");
    fs.put_source("data/b.conf", "b");
    fs.put_file("target/a", "file-occupying-dir");
    let m = mod_ent(
        "app",
        vec![
            entry("data/a.conf", "target/a/x.conf", None),
            entry("data/b.conf", "target/b.conf", None),
        ],
    );
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);

    let actions = drift(&[m], &StateSnapshot::default(), &fs, &intent);
    assert_eq!(actions.len(), 2);
    assert!(matches!(actions[0].step, Step::Skip(_)));
    assert!(
        matches!(actions[1].step, Step::Link),
        "other entry must still link, got {actions:#?}"
    );
}

#[test]
fn enable_empty_node_yields_selection() {
    let fs = InMemoryFs::new();
    let m = mod_ent("empty", vec![]);
    let state = StateSnapshot::default();
    let intent = Intent::from_ids([NodeId::Mod("empty".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(plan.actions.is_empty(), "空模块无文件动作");
    assert_eq!(
        plan.selections,
        vec![Selection {
            id: NodeId::Mod("empty".into()),
            action: SelectionAction::Enable
        }]
    );
}

#[test]
fn disable_empty_node_yields_selection() {
    let fs = InMemoryFs::new();
    let m = mod_ent("empty", vec![]);
    let state = StateSnapshot {
        enabled: std::collections::BTreeSet::from([NodeId::Mod("empty".into())]),
        ..Default::default()
    };
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&Intent::default())
        .unwrap();
    assert!(plan.actions.is_empty());
    assert_eq!(
        plan.selections,
        vec![Selection {
            id: NodeId::Mod("empty".into()),
            action: SelectionAction::Disable
        }]
    );
}

#[test]
fn granularity_implied_change_not_reported() {
    let fs = InMemoryFs::new();
    let main = Opt {
        name: OptName::from("main"),
        entries: vec![entry("data/fish.conf", "target/fish.conf", None)],
        mode: None,
    };
    let m = Mod {
        name: ModName::from("fish"),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: None,
        opts: std::collections::BTreeMap::from([(OptName::from("main"), main)]),
    };
    // state.enabled 是 Mod 粒度，intent 是 Opt 粒度（叶子）——语义等价，不应报选择变更。
    let state = StateSnapshot {
        enabled: std::collections::BTreeSet::from([NodeId::Mod("fish".into())]),
        ..Default::default()
    };
    let intent = Intent::from_ids([NodeId::Opt("fish".into(), "main".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(
        plan.selections.is_empty(),
        "等价粒度不应报选择变更: {:#?}",
        plan.selections
    );
}

/// mv 内容不变 + config 指向新路径后旧 symlink 悬空：recorded hash == 新 source hash，
/// dest 不可解析必须重建。
#[test]
fn dangling_symlink_after_source_rename_yields_relink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/starship2.toml", "s");
    fs.put_symlink("target/starship.toml", "data/starship.toml");
    let m = mod_ent(
        "starship",
        vec![entry(
            "data/starship2.toml",
            "target/starship.toml",
            Some(SyncMode::Symlink),
        )],
    );
    let state = state_with(
        NodeId::Mod("starship".into()),
        "target/starship.toml",
        &fake_hash("s"),
    );
    let intent = Intent::from_ids([NodeId::Mod("starship".into())]);
    let actions = drift(&[m], &state, &fs, &intent);
    assert!(
        actions.iter().any(|a| matches!(a.step, Step::Link)),
        "悬空链接必须重建: {actions:#?}"
    );
}

/// symlink 存在且可解析，但指向别处（非配置 source）→ 同样重建（target 必须镜像 config）。
#[test]
fn symlink_pointing_elsewhere_yields_relink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/a.conf", "same");
    fs.put_source("data/other.conf", "same"); // 同内容，排除 hash 差异干扰
    fs.put_symlink("target/a.conf", "data/other.conf");
    let m = mod_ent(
        "app",
        vec![entry(
            "data/a.conf",
            "target/a.conf",
            Some(SyncMode::Symlink),
        )],
    );
    let state = state_with(
        NodeId::Mod("app".into()),
        "target/a.conf",
        &fake_hash("same"),
    );
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let actions = drift(&[m], &state, &fs, &intent);
    assert!(
        actions.iter().any(|a| matches!(a.step, Step::Link)),
        "异指链接必须重建: {actions:#?}"
    );
}

/// target 搬家且内容 hash 一致（纯改名/搬家）→ 两行：Link（新 target）+ Unlink（旧 target）。
/// 无合并、无 remove_target——旧路径删除在 plan 中可见。
#[test]
fn target_move_same_content_yields_link_and_unlink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/s.conf", "s");
    fs.put_symlink("target/a", "data/s.conf");
    let m = mod_ent(
        "app",
        vec![entry("data/s.conf", "target/b", Some(SyncMode::Symlink))],
    );
    let state = state_with(NodeId::Mod("app".into()), "target/a", &fake_hash("s"));
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    let kinds: Vec<&str> = plan
        .actions
        .iter()
        .map(|a| match a.step {
            Step::Link => "link",
            Step::Unlink => "unlink",
            ref other => panic!("unexpected action {other:#?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["link", "unlink"],
        "搬家显示 + 与 - 两行: {plan:#?}"
    );
    assert!(
        plan.actions
            .iter()
            .all(|a| a.annotation != Annotation::Update),
        "搬家新 target 无记录 = 新增非修改: {:#?}",
        plan.actions
    );
}

/// target 搬家同时内容也变 → 不合并（如实显示 Link+Unlink 两条变化）。
#[test]
fn target_move_different_content_keeps_unlink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/s.conf", "changed");
    fs.put_symlink("target/a", "data/s.conf");
    let m = mod_ent(
        "app",
        vec![entry("data/s.conf", "target/b", Some(SyncMode::Symlink))],
    );
    let state = state_with(NodeId::Mod("app".into()), "target/a", &fake_hash("old"));
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    let kinds: Vec<&str> = plan
        .actions
        .iter()
        .map(|a| match a.step {
            Step::Link => "link",
            Step::Unlink => "unlink",
            ref other => panic!("unexpected action {other:#?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["link", "unlink"],
        "内容也变时不得合并: {plan:#?}"
    );
}

/// 原地修改标注（`~`）：state 已有同 (id, target) 记录的重建（如异指 relink）→ 标注 `Annotation::Update`，
/// 展示层画 `~`；首次安装（无记录）的 Link 不标 Update（画 `+`）。
#[test]
fn recorded_target_relink_is_flagged_update() {
    let fs = InMemoryFs::new();
    fs.put_source("data/s.conf", "s");
    fs.put_symlink("target/a", "data/gone");
    let m = mod_ent(
        "app",
        vec![entry("data/s.conf", "target/a", Some(SyncMode::Symlink))],
    );
    let state = state_with(NodeId::Mod("app".into()), "target/a", &fake_hash("s"));
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(
        plan.actions.iter().any(|a| matches!(a.step, Step::Link)),
        "异指链接必须重建: {plan:#?}"
    );
    assert!(
        plan.actions.iter().any(|a| {
            a.annotation == Annotation::Update
                && a.entry.id == NodeId::Mod("app".into())
                && a.entry.target == SystemPath(PathBuf::from("target/a"))
        }),
        "已有记录的 relink 应标注 Update: {:#?}",
        plan.actions
    );

    let fs2 = InMemoryFs::new();
    fs2.put_source("data/s.conf", "s");
    let m2 = mod_ent(
        "app",
        vec![entry("data/s.conf", "target/b", Some(SyncMode::Symlink))],
    );
    let state2 = StateSnapshot::default();
    let plan2 = Reconciler::new(&config_from(&[m2]), &state2, &fs2)
        .drift(&intent)
        .unwrap();
    assert!(
        plan2.actions.iter().any(|a| matches!(a.step, Step::Link)),
        "首次安装应 Link"
    );
    assert!(
        plan2
            .actions
            .iter()
            .all(|a| a.annotation != Annotation::Update),
        "首次安装不得标为原地修改: {:#?}",
        plan2.actions
    );
}

/// 两个同 hash stale + 一个新 target：stale 全量 Unlink（字典序确定），新 target Link。
#[test]
fn two_same_hash_stale_all_unlink() {
    let fs = InMemoryFs::new();
    fs.put_source("data/s.conf", "s");
    let m = mod_ent(
        "app",
        vec![entry("data/s.conf", "target/b", Some(SyncMode::Symlink))],
    );
    let state = StateSnapshot {
        nodes: std::collections::BTreeMap::from([(
            NodeId::Mod(ModName::from("app")),
            NodeRecord {
                entries: std::collections::BTreeMap::from([
                    (SystemPath(PathBuf::from("target/a1")), fake_hash("s")),
                    (SystemPath(PathBuf::from("target/a2")), fake_hash("s")),
                ]),
            },
        )]),
        ..Default::default()
    };
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    let kinds: Vec<&str> = plan
        .actions
        .iter()
        .map(|a| match a.step {
            Step::Link => "link",
            Step::Unlink => "unlink",
            ref other => panic!("unexpected action {other:#?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["link", "unlink", "unlink"],
        "stale 全量 Unlink 不配对: {plan:#?}"
    );
    let unlinks: Vec<String> = plan
        .actions
        .iter()
        .filter_map(|a| match a.step {
            Step::Unlink => Some(a.entry.target.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        unlinks,
        vec!["target/a1", "target/a2"],
        "stale 按字典序 Unlink: {plan:#?}"
    );
}

/// plan 注解数据：无记录真文件 target → Annotation::Backup（首备意图）；Remove 命中
/// state.backups → Annotation::Restore（还原意图）。纯三表 + stat，不产生 IO。
#[test]
fn first_backup_and_restore_appear_in_plan() {
    use ronf_core::state::BackupRecord;

    let fs = InMemoryFs::new();
    fs.put_source("data/s.conf", "s");
    fs.put_file("target/real.conf", "user file");
    let m = mod_ent("app", vec![entry("data/s.conf", "target/real.conf", None)]);
    let state = StateSnapshot {
        nodes: std::collections::BTreeMap::from([(
            NodeId::Mod(ModName::from("gone")),
            NodeRecord {
                entries: std::collections::BTreeMap::from([(
                    SystemPath(PathBuf::from("target/gone.conf")),
                    fake_hash("s"),
                )]),
            },
        )]),
        backups: vec![BackupRecord {
            id: NodeId::Mod(ModName::from("gone")),
            target_path: SystemPath(PathBuf::from("target/gone.conf")),
            backup_path: PathBuf::from(".ronf/backup/gone/t-gone.conf"),
        }],
        ..Default::default()
    };
    let intent = Intent::from_ids([NodeId::Mod("app".into())]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(
        plan.actions.iter().any(|a| {
            a.annotation == Annotation::Backup
                && a.entry.id == NodeId::Mod("app".into())
                && a.entry.target == SystemPath(PathBuf::from("target/real.conf"))
        }),
        "首备意图应标注 Backup: {:#?}",
        plan.actions
    );
    assert!(
        plan.actions.iter().any(|a| {
            a.annotation == Annotation::Restore
                && a.entry.id == NodeId::Mod("gone".into())
                && a.entry.target == SystemPath(PathBuf::from("target/gone.conf"))
        }),
        "还原意图应进 plan annotation: {:#?}",
        plan.actions
    );
}

#[test]
fn loop2_keeps_a_coarse_mod_record_when_the_intent_holds_an_opt() {
    let fs = InMemoryFs::new();
    fs.put_source("data/a", "A");
    let opt = Opt {
        name: OptName::from("base"),
        entries: vec![entry("data/a", "target/a", None)],
        mode: None,
    };
    let m = Mod {
        name: ModName::from("kde"),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: None,
        opts: std::collections::BTreeMap::from([(OptName::from("base"), opt)]),
    };
    let state = StateSnapshot {
        enabled: std::collections::BTreeSet::from([NodeId::Opt(
            ModName::from("kde"),
            OptName::from("base"),
        )]),
        nodes: std::collections::BTreeMap::from([(
            NodeId::Mod(ModName::from("kde")),
            NodeRecord {
                entries: std::collections::BTreeMap::from([(
                    SystemPath(PathBuf::from("target/a")),
                    fake_hash("A"),
                )]),
            },
        )]),
        ..Default::default()
    };
    let intent = Intent::from_ids([NodeId::Opt(ModName::from("kde"), OptName::from("base"))]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(
        !plan.actions.iter().any(|a| matches!(a.step, Step::Remove)),
        "a coarse record covering an enabled opt must not be removed: {plan:#?}"
    );
}

#[test]
fn opt_mode_applies_when_the_intent_is_mod_granular() {
    let fs = InMemoryFs::new();
    fs.put_source("data/a", "A");
    let opt = Opt {
        name: OptName::from("base"),
        entries: vec![entry("data/a", "target/a", None)],
        mode: Some(SyncMode::Copy),
    };
    let m = Mod {
        name: ModName::from("kde"),
        entries: vec![],
        mode: None,
        tags: vec![],
        docs: None,
        opts: std::collections::BTreeMap::from([(OptName::from("base"), opt)]),
    };
    let state = StateSnapshot {
        enabled: std::collections::BTreeSet::from([NodeId::Mod(ModName::from("kde"))]),
        ..Default::default()
    };
    let intent = Intent::from_ids([NodeId::Mod(ModName::from("kde"))]);
    let plan = Reconciler::new(&config_from(&[m]), &state, &fs)
        .drift(&intent)
        .unwrap();
    assert!(
        plan.actions.iter().any(|a| matches!(a.step, Step::Copy)),
        "opt copy mode must survive a mod-granular intent: {plan:#?}"
    );
}
