use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ronf_core::ids::NodeId;

use super::{
    super::{
        state::{AppState, Effect, Overlay, ViewData},
        tree::DisplayRow,
    },
    profile::handle_profile_key,
};

pub(super) fn clamp(cursor: usize, total: usize) -> usize {
    if total == 0 { 0 } else { cursor.min(total - 1) }
}

pub(super) fn handle_key(state: &mut AppState, key: KeyEvent, view: &ViewData) -> Vec<Effect> {
    match state.overlay {
        Overlay::Help => {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?')
            ) {
                state.overlay = Overlay::None;
            }
            return Vec::new();
        }
        Overlay::Profiles => return handle_profile_key(state, key, view),
        Overlay::Search => {
            match key.code {
                KeyCode::Esc => {
                    state.overlay = Overlay::None;
                    state.filter.clear();
                }
                KeyCode::Enter => state.overlay = Overlay::None,
                KeyCode::Backspace => {
                    state.filter.pop();
                }
                KeyCode::Char(c) if !c.is_control() => state.filter.push(c),
                _ => {}
            }
            return Vec::new();
        }
        Overlay::None => {}
    }

    match key.code {
        KeyCode::Char('q') => return vec![Effect::Quit],
        KeyCode::Char('?') => state.overlay = Overlay::Help,
        KeyCode::Char('/') => {
            state.overlay = Overlay::Search;
            state.filter.clear();
        }
        KeyCode::Tab => {
            state.focus = match state.focus {
                super::super::state::Focus::Tree => super::super::state::Focus::Detail,
                super::super::state::Focus::Detail => super::super::state::Focus::Plan,
                super::super::state::Focus::Plan => super::super::state::Focus::Tree,
            };
        }
        KeyCode::BackTab => {
            state.focus = match state.focus {
                super::super::state::Focus::Tree => super::super::state::Focus::Plan,
                super::super::state::Focus::Detail => super::super::state::Focus::Tree,
                super::super::state::Focus::Plan => super::super::state::Focus::Detail,
            };
        }
        KeyCode::Esc => state.filter.clear(),
        KeyCode::Char('j') | KeyCode::Down if state.focus == super::super::state::Focus::Detail => {
            state.detail_scroll = state.detail_scroll.saturating_add(1);
        }
        KeyCode::Char('k') | KeyCode::Up if state.focus == super::super::state::Focus::Detail => {
            state.detail_scroll = state.detail_scroll.saturating_sub(1);
        }
        KeyCode::Char('j') | KeyCode::Down if state.focus == super::super::state::Focus::Plan => {
            state.plan_scroll = state.plan_scroll.saturating_add(1);
        }
        KeyCode::Char('k') | KeyCode::Up if state.focus == super::super::state::Focus::Plan => {
            state.plan_scroll = state.plan_scroll.saturating_sub(1);
        }
        _ => return handle_tree_key(state, key, view),
    }
    Vec::new()
}

fn handle_tree_key(state: &mut AppState, key: KeyEvent, view: &ViewData) -> Vec<Effect> {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let rows = &view.rows;
    let total = rows.len();
    let half = (state.tree_height / 2).max(1) as usize;
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            let mut c = clamp(state.cursor.saturating_add(1), total);
            while c < total && !rows[c].is_selectable() {
                c = c.saturating_add(1);
            }
            state.cursor = c;
        }
        KeyCode::Char('k') | KeyCode::Up => {
            let mut c = state.cursor.saturating_sub(1);
            while c > 0 && !rows[c].is_selectable() {
                c = c.saturating_sub(1);
            }
            state.cursor = c;
        }
        KeyCode::Char('g') if !ctrl => state.cursor = 0,
        KeyCode::Char('G') => state.cursor = total.saturating_sub(1),
        KeyCode::Char('d') if ctrl => {
            state.cursor = clamp(state.cursor.saturating_add(half), total);
        }
        KeyCode::Char('u') if ctrl => {
            state.cursor = state.cursor.saturating_sub(half);
        }
        KeyCode::Char(' ') => {
            toggle_item(state, rows, view);
            return vec![Effect::Recompute];
        }
        KeyCode::Char('h') => collapse(state, rows, true),
        KeyCode::Char('l') => collapse(state, rows, false),
        KeyCode::Char('s') => return vec![Effect::Apply(state.intent.clone())],
        KeyCode::Char('p') => {
            state.overlay = Overlay::Profiles;
            state.profile_cursor = 0;
        }
        _ => {}
    }
    Vec::new()
}

fn toggle_item(state: &mut AppState, rows: &[DisplayRow], view: &ViewData) {
    let Some(row) = rows.get(state.cursor).cloned() else {
        return;
    };
    match row.row_type {
        super::super::tree::RowType::Stale | super::super::tree::RowType::Separator => {}
        super::super::tree::RowType::Header => {
            if let Some(id) = &row.id {
                let parts = view.leaves.get(id).cloned().unwrap_or_default();
                let all_enabled = parts.iter().all(|id| state.intent.covers(id));
                if all_enabled {
                    for id in parts {
                        state.intent.without(&id);
                    }
                } else {
                    for id in parts {
                        state.intent.with(&id);
                    }
                }
            }
        }
        super::super::tree::RowType::Mod | super::super::tree::RowType::Part => {
            if let Some(id) = &row.id {
                if state.intent.covers(id) {
                    state.intent.without(id);
                } else {
                    state.intent.with(id);
                }
            }
        }
    }
}

fn collapse(state: &mut AppState, rows: &[DisplayRow], fold: bool) {
    let Some(row) = rows.get(state.cursor) else {
        return;
    };
    match row.row_type {
        super::super::tree::RowType::Header => {
            if fold {
                state.collapsed.insert(row.label.clone());
            } else {
                state.collapsed.remove(&row.label);
            }
        }
        super::super::tree::RowType::Part if fold => {
            let mod_name = row
                .id
                .as_ref()
                .map(|id| id.mod_name().to_string())
                .unwrap_or_default();
            for (i, r) in rows.iter().enumerate().rev() {
                if i < state.cursor
                    && r.row_type == super::super::tree::RowType::Header
                    && matches!(r.id.as_ref(), Some(NodeId::Mod(m)) if m.as_str() == mod_name.as_str())
                {
                    state.cursor = i;
                    state.collapsed.insert(r.label.clone());
                    break;
                }
            }
        }
        _ => {}
    }
}
