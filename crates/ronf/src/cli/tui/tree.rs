use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState},
};
use ronf_core::{ModListView, StaleView, ids::NodeId, status::EntryStatus};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RowType {
    Mod,
    Header,
    Part,
    Separator,
    Stale,
}

#[derive(Clone)]
pub(super) struct DisplayRow {
    pub(super) row_type: RowType,
    pub(super) label: String,
    pub(super) id: Option<NodeId>,
    pub(super) entry_status: EntryStatus,
    pub(super) collapsed: bool,
    pub(super) stale_count: usize,
}

impl DisplayRow {
    pub(super) fn is_selectable(&self) -> bool {
        !matches!(self.row_type, RowType::Separator)
    }
}

pub(super) fn build_rows(
    mods: &ModListView,
    stale: &[StaleView],
    collapsed: &std::collections::HashSet<String>,
    filter: &str,
) -> Vec<DisplayRow> {
    let f = filter.trim().to_lowercase();
    let mut rows = Vec::new();
    for s in &mods.rows {
        if !f.is_empty() && !s.search_text.contains(&f) {
            continue;
        }
        let mod_name = s.name.clone();
        if s.opts.is_empty() {
            rows.push(DisplayRow {
                row_type: RowType::Mod,
                label: mod_name.to_string(),
                id: Some(NodeId::Mod(mod_name.clone())),
                entry_status: s.status,
                collapsed: false,
                stale_count: 0,
            });
        } else {
            let is_collapsed = collapsed.contains(&mod_name.to_string()) && f.is_empty();
            rows.push(DisplayRow {
                row_type: RowType::Header,
                label: mod_name.to_string(),
                id: Some(NodeId::Mod(mod_name.clone())),
                entry_status: EntryStatus::Pending,
                collapsed: is_collapsed,
                stale_count: 0,
            });
            if !is_collapsed || !f.is_empty() {
                for o in &s.opts {
                    if !f.is_empty() && !o.search_text.contains(&f) {
                        continue;
                    }
                    rows.push(DisplayRow {
                        row_type: RowType::Part,
                        label: format!("  {}", o.name),
                        id: Some(NodeId::Opt(mod_name.clone(), o.name.clone())),
                        entry_status: o.status,
                        collapsed: false,
                        stale_count: 0,
                    });
                }
            }
        }
    }
    if !stale.is_empty()
        && (f.is_empty()
            || stale
                .iter()
                .any(|e| e.id.to_string().to_lowercase().contains(&f)))
    {
        rows.push(DisplayRow {
            row_type: RowType::Separator,
            label: "── stale (config removed) ──".into(),
            id: None,
            entry_status: EntryStatus::Broken,
            collapsed: false,
            stale_count: 0,
        });
        for e in stale {
            if !f.is_empty() && !e.id.to_string().to_lowercase().contains(&f) {
                continue;
            }
            rows.push(DisplayRow {
                row_type: RowType::Stale,
                label: format!("  {}", e.id),
                id: Some(e.id.clone()),
                entry_status: EntryStatus::Broken,
                collapsed: false,
                stale_count: e.entry_count,
            });
        }
    }
    rows
}

fn icon_and_color(row: &DisplayRow, enabled: bool) -> (String, Color) {
    let p = super::theme::Palette::dark();
    match row.row_type {
        RowType::Separator => (String::new(), p.dim),
        RowType::Header => {
            if row.collapsed {
                ("▸ ".into(), p.accent)
            } else {
                ("▾ ".into(), p.accent)
            }
        }
        RowType::Stale => (" ✗".into(), p.stale),
        RowType::Mod | RowType::Part => {
            if !enabled {
                (" ◌".into(), p.dim)
            } else {
                let (glyph, tone) = crate::cli::render::entry_icon(row.entry_status);
                (format!(" {glyph}"), p.tone_color(tone))
            }
        }
    }
}

pub(super) fn is_row_enabled(app: &super::state::AppState, row: &DisplayRow) -> bool {
    match row.id.as_ref() {
        Some(id) if row.row_type != RowType::Stale => app.intent.includes(id),
        _ => false,
    }
}

pub(super) fn draw_tree(
    f: &mut Frame,
    area: Rect,
    app: &super::state::AppState,
    rows: &[DisplayRow],
    focused: bool,
) {
    let p = super::theme::Palette::dark();
    let items: Vec<ListItem> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let enabled = is_row_enabled(app, row);
            let (icon, color) = icon_and_color(row, enabled);
            let label = match row.row_type {
                RowType::Part | RowType::Stale => format!("  {}{}", icon, row.label.trim_start()),
                _ => format!("{}{}", icon, row.label),
            };
            let style = if i == app.cursor && focused {
                Style::new().fg(p.accent)
            } else {
                Style::new().fg(color)
            };
            let prefix = if i == app.cursor && focused {
                "▶"
            } else {
                " "
            };
            ListItem::new(Line::from(vec![
                Span::styled(prefix, style),
                Span::styled(format!(" {}", label), style),
            ]))
            .style(style)
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.cursor));
    let list = List::new(items)
        .block(
            Block::default()
                .title(" Mods ")
                .borders(Borders::ALL)
                .border_style(if focused { p.focus() } else { p.border() }),
        )
        .highlight_style(Style::new());
    f.render_stateful_widget(list, area, &mut state);
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use ronf_core::{ModListOpt, ModListRow, ModListView};

    use super::*;

    fn row(
        name: &str,
        status: EntryStatus,
        search: &str,
        opts: Vec<(&str, EntryStatus, &str)>,
    ) -> ModListRow {
        ModListRow {
            name: name.into(),
            enabled: false,
            status,
            tags: Vec::new(),
            entry_count: opts.iter().map(|_| 1).sum::<usize>().max(1),
            opts: opts
                .into_iter()
                .map(|(n, st, se)| ModListOpt {
                    name: n.into(),
                    status: st,
                    entry_count: 1,
                    search_text: se.into(),
                })
                .collect(),
            search_text: search.into(),
        }
    }

    fn rows_for(rows: Vec<ModListRow>, filter: &str) -> Vec<String> {
        let list = ModListView { rows };
        build_rows(&list, &[], &HashSet::new(), filter)
            .iter()
            .map(|r| r.label.clone())
            .collect()
    }

    #[test]
    fn filter_matches_mod_name() {
        assert_eq!(
            rows_for(
                vec![row("kitty", EntryStatus::Pending, "kitty", vec![])],
                "kit"
            ),
            vec!["kitty"]
        );
    }

    #[test]
    fn filter_no_match_is_empty() {
        assert!(
            rows_for(
                vec![row("kitty", EntryStatus::Pending, "kitty", vec![])],
                "zzz"
            )
            .is_empty()
        );
    }

    #[test]
    fn filter_matches_entry_target() {
        assert_eq!(
            rows_for(
                vec![row(
                    "kde",
                    EntryStatus::Pending,
                    "kde /home/u/.config/kitty.conf",
                    vec![]
                )],
                "kitty.conf"
            ),
            vec!["kde"]
        );
    }

    #[test]
    fn filter_matches_opt_name_and_expands() {
        assert_eq!(
            rows_for(
                vec![row(
                    "kde",
                    EntryStatus::Pending,
                    "kde base konsole",
                    vec![
                        ("base", EntryStatus::Pending, "base"),
                        ("konsole", EntryStatus::Pending, "konsole"),
                    ]
                )],
                "konsole"
            ),
            vec!["kde", "  konsole"]
        );
    }

    #[test]
    fn filter_expands_matching_opt_in_collapsed_mod() {
        let mut collapsed = HashSet::new();
        collapsed.insert("kde".to_string());
        let list = ModListView {
            rows: vec![row(
                "kde",
                EntryStatus::Pending,
                "kde base konsole",
                vec![
                    ("base", EntryStatus::Pending, "base"),
                    ("konsole", EntryStatus::Pending, "konsole"),
                ],
            )],
        };
        let rows: Vec<_> = build_rows(&list, &[], &collapsed, "konsole")
            .into_iter()
            .map(|r| r.label)
            .collect();
        assert_eq!(rows, vec!["kde", "  konsole"]);
    }

    #[test]
    fn no_filter_keeps_collapsed() {
        let mut collapsed = HashSet::new();
        collapsed.insert("kde".to_string());
        let list = ModListView {
            rows: vec![row(
                "kde",
                EntryStatus::Pending,
                "kde base",
                vec![("base", EntryStatus::Pending, "base")],
            )],
        };
        let rows: Vec<_> = build_rows(&list, &[], &collapsed, "")
            .into_iter()
            .map(|r| r.label)
            .collect();
        assert_eq!(rows, vec!["kde"]);
    }
}
