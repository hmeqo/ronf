use std::{collections::HashMap, io, time::Duration};

use anyhow::Result;
use crossterm::event::{self, Event};
use ratatui::{
    Frame, Terminal,
    layout::{Constraint, Layout},
};
use ronf_core::{ListFilter, RonfSvc, ids::NodeId};

use super::{
    detail::draw_detail,
    footer::draw_footer,
    plan::draw_plan,
    profiles::draw_profile_overlay,
    state::{AppState, Effect, Msg, Overlay, ProfileLoad, ViewData},
    terminal::TerminalSession,
    tree::{build_rows, draw_tree},
    update::update,
};

pub fn run_tui() -> Result<()> {
    let repo_root = std::env::current_dir()?;
    let (mut ronf, _lock) = crate::cli::assembly::load_locked(repo_root)?;

    let _session = TerminalSession::enter()?;
    let mut terminal = Terminal::new(ratatui::backend::CrosstermBackend::new(io::stdout()))?;
    let mut app = AppState::new(ronf.current_intent());
    refresh_plan(&mut app, &ronf);

    loop {
        let reload = match ronf.reload_if_changed() {
            Ok(true) => Some(Ok(())),
            Ok(false) => None,
            Err(e) => Some(Err(e.to_string())),
        };
        if let Some(reload) = reload {
            let view = build_view(&ronf, &app);
            for effect in update(&mut app, Msg::Reloaded(reload), &view) {
                apply_effect(&mut app, &mut ronf, effect);
            }
        }
        let view = build_view(&ronf, &app);
        let height = terminal.size()?.height.saturating_sub(1);
        for effect in update(&mut app, Msg::TreeHeight(height), &view) {
            apply_effect(&mut app, &mut ronf, effect);
        }
        terminal.draw(|f| draw(f, &app, &view))?;

        if !event::poll(Duration::from_millis(100))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        let effects = update(&mut app, Msg::Key(key), &view);
        for effect in effects {
            if matches!(effect, Effect::Quit) {
                return Ok(());
            }
            apply_effect(&mut app, &mut ronf, effect);
        }
    }
}

fn apply_effect(app: &mut AppState, ronf: &mut RonfSvc, effect: Effect) {
    match effect {
        Effect::Quit => {}
        Effect::Recompute => refresh_plan(app, ronf),
        Effect::Apply(intent) => {
            let result = ronf.apply_intent(&intent).map_err(|e| e.to_string());
            let view = build_view(ronf, app);
            for follow in update(app, Msg::Applied(result), &view) {
                apply_effect(app, ronf, follow);
            }
        }
    }
}

fn refresh_plan(app: &mut AppState, ronf: &RonfSvc) {
    match ronf.drift_plan(&app.intent) {
        Ok(plan) => {
            app.cached_view = Some(ronf.plan_view(&plan));
            app.plan_error = None;
        }
        Err(e) => {
            app.cached_view = None;
            app.plan_error = Some(e.to_string());
        }
    }
}

fn build_view(ronf: &RonfSvc, app: &AppState) -> ViewData {
    let statuses = ronf.statuses(&app.intent);
    let stale = ronf.stale();
    let mods = ronf_core::view::list::build(
        &statuses,
        ronf.config(),
        &ListFilter {
            profile: None,
            installed_only: false,
        },
    );
    let rows = build_rows(&mods, &stale, &app.collapsed, &app.filter);
    let counts = ronf_core::view::counts(&statuses, stale.len());
    let profiles = ronf.list_profiles();
    let profile_leaves = profiles
        .iter()
        .map(|name| {
            let mods = ronf.find_profile_mods(name);
            if mods.is_empty() {
                return (name.clone(), ProfileLoad::Empty);
            }
            let mut leaves = Vec::new();
            for m in mods {
                match ronf.config().leaves(&NodeId::Mod(m.as_str().into())) {
                    Ok(mut node_leaves) => leaves.append(&mut node_leaves),
                    Err(_) => return (name.clone(), ProfileLoad::UnknownMod(m)),
                }
            }
            (name.clone(), ProfileLoad::Leaves(leaves))
        })
        .collect();
    let profile_mods = profiles
        .iter()
        .map(|name| ronf.find_profile_mods(name))
        .collect();
    let mut leaves = HashMap::new();
    for m in ronf.config().mods() {
        let id = NodeId::Mod(m.name.clone());
        leaves.insert(id.clone(), ronf.config().leaves(&id).unwrap_or_default());
        for opt in m.opts.values() {
            let opt_id = NodeId::Opt(m.name.clone(), opt.name.clone());
            leaves.insert(
                opt_id.clone(),
                ronf.config().leaves(&opt_id).unwrap_or_default(),
            );
        }
    }
    let detail = rows
        .get(app.cursor)
        .and_then(|row| row.id.clone())
        .and_then(|id| ronf_core::view::detail::build(&statuses, ronf.config(), &id).ok());
    ViewData {
        plan: app.cached_view.clone(),
        plan_error: app.plan_error.clone(),
        detail,
        rows,
        counts,
        profiles,
        profile_leaves,
        profile_mods,
        active_profile: ronf.active_profile(&app.intent).map(|p| p.to_string()),
        leaves,
    }
}

fn draw(f: &mut Frame, app: &AppState, view: &ViewData) {
    let [main, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(f.area());
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(main);
    let [detail_area, plan_area] =
        Layout::vertical([Constraint::Percentage(65), Constraint::Percentage(35)]).areas(right);

    draw_tree(
        f,
        left,
        app,
        &view.rows,
        app.focus == super::state::Focus::Tree,
    );
    draw_detail(
        f,
        detail_area,
        app,
        &view.rows,
        &view.detail,
        app.focus == super::state::Focus::Detail,
        app.detail_scroll,
    );
    draw_plan(
        f,
        plan_area,
        view.plan.as_ref(),
        view.plan_error.as_deref(),
        app.focus == super::state::Focus::Plan,
        app.plan_scroll,
    );

    match app.overlay {
        Overlay::Profiles => draw_profile_overlay(f, f.area(), app, view),
        Overlay::Help => super::help::draw_help(f, f.area()),
        Overlay::None | Overlay::Search => {}
    }

    draw_footer(f, footer, view.counts, app, view);
}
