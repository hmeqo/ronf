use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

pub(super) fn draw_profile_overlay(
    f: &mut Frame,
    area: Rect,
    app: &super::state::AppState,
    view: &super::state::ViewData,
) {
    let popup = centered_rect(60, 50, area);
    f.render_widget(Clear, popup);
    let block = Block::default().title(" Profiles ").borders(Borders::ALL);
    let inner = block.inner(popup);
    f.render_widget(block, popup);

    let [list_area, detail_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(4)]).areas(inner);

    let total = view.profiles.len() + 1;
    let mut rows: Vec<String> = view
        .profiles
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let sel = if i == app.profile_cursor {
                "▸ "
            } else {
                "  "
            };
            let cur = if view.active_profile.as_deref() == Some(name.as_str()) {
                " ◉"
            } else {
                ""
            };
            format!("{}{}{}", sel, name, cur)
        })
        .collect();
    let last_sel = if app.profile_cursor >= view.profiles.len() {
        "▸ "
    } else {
        "  "
    };
    let last_cur = if view.active_profile.is_none() {
        " ◉"
    } else {
        ""
    };
    rows.push(format!("{}(none){}", last_sel, last_cur));

    let items: Vec<ListItem> = rows
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let p = super::theme::Palette::dark();
            let style = if i == app.profile_cursor.min(total - 1) {
                Style::new().fg(p.accent).add_modifier(Modifier::REVERSED)
            } else {
                Style::new().fg(p.text)
            };
            ListItem::new(label.clone()).style(style)
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(app.profile_cursor.min(total - 1)));
    let list = List::new(items).highlight_style(Style::new().add_modifier(Modifier::REVERSED));
    f.render_stateful_widget(list, list_area, &mut state);

    let detail = if app.profile_cursor < view.profiles.len() {
        let name = &view.profiles[app.profile_cursor];
        let mods = view
            .profile_mods
            .get(app.profile_cursor)
            .cloned()
            .unwrap_or_default();
        format!(
            "{name}: {}",
            if mods.is_empty() {
                "(empty)".to_string()
            } else {
                mods.join(", ")
            }
        )
    } else {
        "Clear all selections and go back to manual mode. Enter/Space switches (replaces current selections); a adds this profile on top (keeps other selections).".into()
    };
    let p = Paragraph::new(detail).wrap(Wrap { trim: false });
    f.render_widget(p, detail_area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let v = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);
    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(v[1])[1]
}
