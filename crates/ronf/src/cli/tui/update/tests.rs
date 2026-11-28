use std::collections::HashMap;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ronf_core::{
    Counts, ModDetailView,
    ids::{ModName, NodeId},
    intent::Intent,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    plan::EntryRef,
    report::{ActionResult, Outcome, SyncReport},
};

use super::*;
use crate::cli::tui::{
    state::{AppState, Effect, Msg, Overlay, ProfileLoad},
    tree::{DisplayRow, RowType},
};

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn view() -> ViewData {
    ViewData {
        plan: None,
        plan_error: None,
        detail: None::<ModDetailView>,
        rows: Vec::new(),
        counts: Counts::default(),
        profiles: Vec::new(),
        profile_leaves: Vec::new(),
        profile_mods: Vec::new(),
        active_profile: None,
        leaves: HashMap::new(),
    }
}

fn mod_row(name: &str) -> DisplayRow {
    DisplayRow {
        row_type: RowType::Mod,
        label: name.into(),
        id: Some(NodeId::Mod(ModName::from(name))),
        entry_status: ronf_core::status::EntryStatus::Pending,
        collapsed: false,
        stale_count: 0,
    }
}

#[test]
fn quit_and_overlays() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    assert!(matches!(
        update(&mut state, Msg::Key(key(KeyCode::Char('q'))), &v)[0],
        Effect::Quit
    ));
    update(&mut state, Msg::Key(key(KeyCode::Char('?'))), &v);
    assert_eq!(state.overlay, Overlay::Help);
    update(&mut state, Msg::Key(key(KeyCode::Esc)), &v);
    assert_eq!(state.overlay, Overlay::None);
}

#[test]
fn search_types_and_clears() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    update(&mut state, Msg::Key(key(KeyCode::Char('/'))), &v);
    assert_eq!(state.overlay, Overlay::Search);
    update(&mut state, Msg::Key(key(KeyCode::Char('f'))), &v);
    update(&mut state, Msg::Key(key(KeyCode::Char('i'))), &v);
    assert_eq!(state.filter, "fi");
    update(&mut state, Msg::Key(key(KeyCode::Enter)), &v);
    assert_eq!(state.overlay, Overlay::None);
    assert_eq!(state.filter, "fi", "Enter confirms but keeps the filter");
    update(&mut state, Msg::Key(key(KeyCode::Esc)), &v);
    assert_eq!(state.overlay, Overlay::None);
    assert!(state.filter.is_empty());
}

#[test]
fn focus_cycles_with_tab() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    update(&mut state, Msg::Key(key(KeyCode::Tab)), &v);
    assert_eq!(state.focus, super::super::state::Focus::Detail);
    update(&mut state, Msg::Key(key(KeyCode::Tab)), &v);
    update(&mut state, Msg::Key(key(KeyCode::Tab)), &v);
    assert_eq!(state.focus, super::super::state::Focus::Tree);
}

#[test]
fn space_toggles_a_mod_and_requests_recompute() {
    let mut state = AppState::new(Intent::default());
    let mut v = view();
    v.rows.push(mod_row("a"));
    let id = NodeId::Mod(ModName::from("a"));
    let effects = update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert!(state.intent.covers(&id));
    assert!(matches!(effects[0], Effect::Recompute));
    update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert!(!state.intent.covers(&id));
}

#[test]
fn header_toggles_all_leaves() {
    let mut state = AppState::new(Intent::default());
    let mut v = view();
    let header = DisplayRow {
        row_type: RowType::Header,
        label: "kde".into(),
        id: Some(NodeId::Mod(ModName::from("kde"))),
        entry_status: ronf_core::status::EntryStatus::Pending,
        collapsed: false,
        stale_count: 0,
    };
    v.rows.push(header);
    v.leaves.insert(
        NodeId::Mod(ModName::from("kde")),
        vec![
            NodeId::Opt(ModName::from("kde"), ronf_core::ids::OptName::from("base")),
            NodeId::Opt(
                ModName::from("kde"),
                ronf_core::ids::OptName::from("konsole"),
            ),
        ],
    );
    update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert_eq!(state.intent.as_set().len(), 2);
    update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert!(state.intent.as_set().is_empty());
}

#[test]
fn sync_emits_apply_effect() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    let effects = update(&mut state, Msg::Key(key(KeyCode::Char('s'))), &v);
    assert!(matches!(effects[0], Effect::Apply(_)));
}

#[test]
fn applied_report_sets_message_and_recomputes() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    let report = SyncReport {
        actions: Vec::new(),
        intent_changed: false,
        docs_diffs: Vec::new(),
        notes: Vec::new(),
    };
    let effects = update(&mut state, Msg::Applied(Ok(report)), &v);
    assert!(matches!(effects[0], Effect::Recompute));
    assert!(matches!(
        &state.last_result,
        Some(LastResult::Info(m)) if m == "No changes to sync"
    ));
    update(&mut state, Msg::Applied(Err("boom".into())), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncFailed(m)) if m.contains("boom")
    ));
}

#[test]
fn reload_error_is_a_message_not_a_quit() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    let effects = update(&mut state, Msg::Reloaded(Err("bad toml".into())), &v);
    assert!(matches!(effects[0], Effect::Recompute));
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncFailed(m)) if m.contains("bad toml")
    ));
}

#[test]
fn profile_switch_add_and_clear() {
    let mut state = AppState::new(Intent::default());
    let mut v = view();
    let a = NodeId::Mod(ModName::from("a"));
    let b = NodeId::Mod(ModName::from("b"));
    v.profiles = vec!["p".into(), "q".into()];
    v.profile_leaves = vec![
        ("p".into(), ProfileLoad::Leaves(vec![a.clone()])),
        ("q".into(), ProfileLoad::Leaves(vec![b.clone()])),
    ];
    v.profile_mods = vec![vec!["a".into()], vec!["b".into()]];

    state.overlay = Overlay::Profiles;
    let effects = update(&mut state, Msg::Key(key(KeyCode::Enter)), &v);
    assert!(matches!(effects[0], Effect::Recompute));
    assert_eq!(
        state.intent.as_set(),
        &std::collections::BTreeSet::from([a.clone()])
    );

    state.overlay = Overlay::Profiles;
    state.profile_cursor = 1;
    update(&mut state, Msg::Key(key(KeyCode::Char('a'))), &v);
    assert_eq!(
        state.intent.as_set(),
        &std::collections::BTreeSet::from([a.clone(), b.clone()])
    );

    state.overlay = Overlay::Profiles;
    state.profile_cursor = 2;
    update(&mut state, Msg::Key(key(KeyCode::Enter)), &v);
    assert!(state.intent.as_set().is_empty());
}

#[test]
fn profile_load_reports_empty_and_unknown_mod() {
    let mut state = AppState::new(Intent::default());
    let mut v = view();
    v.profiles = vec!["empty".into(), "unknown".into()];
    v.profile_leaves = vec![
        ("empty".into(), ProfileLoad::Empty),
        ("unknown".into(), ProfileLoad::UnknownMod("gone".into())),
    ];

    state.overlay = Overlay::Profiles;
    update(&mut state, Msg::Key(key(KeyCode::Enter)), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncFailed(m))
            if m == "profile 'empty' has no mods; add at least one before applying it"
    ));

    state.overlay = Overlay::Profiles;
    state.profile_cursor = 1;
    update(&mut state, Msg::Key(key(KeyCode::Char('a'))), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncFailed(m))
            if m == "profile 'unknown' references unknown mod 'gone'"
    ));
    assert!(state.intent.as_set().is_empty());
}

#[test]
fn header_toggles_partially_enabled_leaves() {
    let mut state = AppState::new(Intent::default());
    let mut v = view();
    let kde = NodeId::Mod(ModName::from("kde"));
    let base = NodeId::Opt(ModName::from("kde"), ronf_core::ids::OptName::from("base"));
    let konsole = NodeId::Opt(
        ModName::from("kde"),
        ronf_core::ids::OptName::from("konsole"),
    );
    state.intent = Intent::from_ids([base.clone()]);
    v.rows.push(DisplayRow {
        row_type: RowType::Header,
        label: "kde".into(),
        id: Some(kde.clone()),
        entry_status: ronf_core::status::EntryStatus::Pending,
        collapsed: false,
        stale_count: 0,
    });
    v.leaves.insert(kde, vec![base.clone(), konsole.clone()]);

    update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert!(state.intent.covers(&base));
    assert!(
        state.intent.covers(&konsole),
        "partial header enables the rest"
    );

    update(&mut state, Msg::Key(key(KeyCode::Char(' '))), &v);
    assert!(!state.intent.covers(&base));
    assert!(!state.intent.covers(&konsole), "full header disables all");
}

#[test]
fn applied_report_message_branches_and_key_clears() {
    let mut state = AppState::new(Intent::default());
    let v = view();
    let report = SyncReport {
        actions: Vec::new(),
        intent_changed: true,
        docs_diffs: Vec::new(),
        notes: Vec::new(),
    };
    update(&mut state, Msg::Applied(Ok(report)), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncOk(m)) if m == "Sync complete: intent updated"
    ));

    let report = SyncReport {
        actions: Vec::new(),
        intent_changed: false,
        docs_diffs: vec![ronf_core::report::DocsDiff {
            mod_name: ModName::from("a"),
            is_new: true,
            lines: Vec::new(),
        }],
        notes: Vec::new(),
    };
    update(&mut state, Msg::Applied(Ok(report)), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncOk(m)) if m == "Sync complete: docs updated"
    ));

    let report = SyncReport {
        actions: vec![ActionResult {
            entry: EntryRef {
                id: NodeId::Mod(ModName::from("a")),
                source: RepoPath(std::path::PathBuf::from("data/a")),
                target: SystemPath(std::path::PathBuf::from("target/a")),
                mode: SyncMode::Symlink,
            },
            outcome: Outcome::Linked,
        }],
        intent_changed: false,
        docs_diffs: Vec::new(),
        notes: Vec::new(),
    };
    update(&mut state, Msg::Applied(Ok(report)), &v);
    assert!(matches!(
        &state.last_result,
        Some(LastResult::SyncOk(m)) if m == "Sync complete: 1 actions"
    ));

    update(&mut state, Msg::Key(key(KeyCode::Char('z'))), &v);
    assert!(
        state.last_result.is_none(),
        "any key press clears the message"
    );
}
