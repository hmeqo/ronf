use std::collections::{HashMap, HashSet};

use ronf_core::{Counts, ModDetailView, PlanView, ids::NodeId, intent::Intent, report::SyncReport};

use super::tree::DisplayRow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tree,
    Detail,
    Plan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    None,
    Help,
    Profiles,
    Search,
}

/// Bottom status-bar message.
#[derive(Debug, Clone)]
pub enum LastResult {
    SyncOk(String),
    SyncFailed(String),
    Info(String),
}

pub struct AppState {
    pub intent: Intent,
    pub cursor: usize,
    pub collapsed: HashSet<String>,
    pub cached_view: Option<PlanView>,
    pub last_result: Option<LastResult>,
    pub overlay: Overlay,
    pub profile_cursor: usize,
    pub filter: String,
    pub tree_height: u16,
    pub plan_error: Option<String>,
    pub focus: Focus,
    pub detail_scroll: u16,
    pub plan_scroll: u16,
}

impl AppState {
    pub fn new(intent: Intent) -> Self {
        Self {
            intent,
            cursor: 0,
            collapsed: HashSet::new(),
            cached_view: None,
            last_result: None,
            overlay: Overlay::None,
            profile_cursor: 0,
            filter: String::new(),
            tree_height: 0,
            plan_error: None,
            focus: Focus::Tree,
            detail_scroll: 0,
            plan_scroll: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ProfileLoad {
    Leaves(Vec<NodeId>),
    Empty,
    UnknownMod(String),
}

pub struct ViewData {
    pub detail: Option<ModDetailView>,
    pub rows: Vec<DisplayRow>,
    pub counts: Counts,
    pub plan: Option<PlanView>,
    pub plan_error: Option<String>,
    pub profiles: Vec<String>,
    pub profile_leaves: Vec<(String, ProfileLoad)>,
    pub profile_mods: Vec<Vec<String>>,
    pub active_profile: Option<String>,
    /// Leaves for every declared node (Mod and Opt).
    pub leaves: HashMap<NodeId, Vec<NodeId>>,
}

#[derive(Debug)]
pub enum Msg {
    Key(crossterm::event::KeyEvent),
    Applied(Result<SyncReport, String>),
    Reloaded(Result<(), String>),
    TreeHeight(u16),
}

#[derive(Debug)]
pub enum Effect {
    Quit,
    Recompute,
    Apply(Intent),
}
