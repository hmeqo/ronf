use key::handle_key;

use super::state::{AppState, Effect, LastResult, Msg, ViewData};

mod key;
mod profile;
#[cfg(test)]
mod tests;

pub fn update(state: &mut AppState, msg: Msg, view: &ViewData) -> Vec<Effect> {
    match msg {
        Msg::TreeHeight(height) => {
            state.tree_height = height;
            Vec::new()
        }
        Msg::Reloaded(result) => {
            state.last_result = Some(match result {
                Ok(()) => LastResult::Info("ronf.toml reloaded".into()),
                Err(e) => LastResult::SyncFailed(e),
            });
            vec![Effect::Recompute]
        }
        Msg::Applied(result) => {
            state.last_result = Some(match result {
                Ok(report) => {
                    let nothing = report.actions.is_empty()
                        && !report.intent_changed
                        && report.docs_diffs.is_empty();
                    if nothing {
                        LastResult::Info("No changes to sync".into())
                    } else if report.actions.is_empty() && !report.intent_changed {
                        LastResult::SyncOk("Sync complete: docs updated".into())
                    } else if report.actions.is_empty() {
                        LastResult::SyncOk("Sync complete: intent updated".into())
                    } else {
                        LastResult::SyncOk(format!(
                            "Sync complete: {} actions",
                            report.actions.len()
                        ))
                    }
                }
                Err(e) => LastResult::SyncFailed(format!("Sync failed: {e}")),
            });
            vec![Effect::Recompute]
        }
        Msg::Key(key) => {
            if key.kind != crossterm::event::KeyEventKind::Press {
                return Vec::new();
            }
            state.last_result = None;
            handle_key(state, key, view)
        }
    }
}
