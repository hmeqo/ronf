use crossterm::event::{KeyCode, KeyEvent};

use super::{
    super::state::{AppState, Effect, LastResult, Overlay, ProfileLoad, ViewData},
    key::clamp,
};

pub(super) fn handle_profile_key(
    state: &mut AppState,
    key: KeyEvent,
    view: &ViewData,
) -> Vec<Effect> {
    let total = view.profiles.len() + 1;
    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            state.profile_cursor = clamp(state.profile_cursor.saturating_add(1), total);
            Vec::new()
        }
        KeyCode::Char('k') | KeyCode::Up => {
            state.profile_cursor = state.profile_cursor.saturating_sub(1);
            Vec::new()
        }
        KeyCode::Esc => {
            state.overlay = Overlay::None;
            Vec::new()
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            if state.profile_cursor < view.profiles.len() {
                match view.profile_leaves.get(state.profile_cursor) {
                    Some((name, ProfileLoad::Leaves(leaves))) => {
                        state.intent = ronf_core::intent::Intent::from_ids(leaves.clone());
                        state.last_result =
                            Some(LastResult::Info(format!("Profile loaded: {name}")));
                    }
                    Some((name, load)) => {
                        state.last_result = profile_failure(name, load).map(LastResult::SyncFailed);
                    }
                    None => {}
                }
            } else {
                state.intent = ronf_core::intent::Intent::default();
                state.last_result = Some(LastResult::Info("Profile cleared".into()));
            }
            state.overlay = Overlay::None;
            vec![Effect::Recompute]
        }
        KeyCode::Char('a') => match view.profile_leaves.get(state.profile_cursor) {
            Some((name, ProfileLoad::Leaves(leaves))) => {
                state.intent.union(leaves.iter().cloned());
                state.last_result = Some(LastResult::Info(format!("Profile added: {name}")));
                state.overlay = Overlay::None;
                vec![Effect::Recompute]
            }
            Some((name, load)) => {
                state.last_result = profile_failure(name, load).map(LastResult::SyncFailed);
                state.overlay = Overlay::None;
                Vec::new()
            }
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

fn profile_failure(name: &str, load: &ProfileLoad) -> Option<String> {
    match load {
        ProfileLoad::Empty => Some(format!(
            "profile '{name}' has no mods; add at least one before applying it"
        )),
        ProfileLoad::UnknownMod(m) => {
            Some(format!("profile '{name}' references unknown mod '{m}'"))
        }
        ProfileLoad::Leaves(_) => None,
    }
}
