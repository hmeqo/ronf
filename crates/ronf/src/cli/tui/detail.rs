use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use ronf_core::{DetailEntry, DetailLabel, ModDetailView, status::EntryStatus};

use super::{
    state::AppState,
    theme::{Palette, pad},
    tree::{DisplayRow, RowType},
};

/// source column width; longer text is truncated so targets align.
const SRC_W: usize = 32;

fn entry_line(e: &DetailEntry, p: &Palette) -> Line<'static> {
    let (glyph, tone) = crate::cli::render::entry_icon(e.status);
    let icon_style = Style::new().fg(p.tone_color(tone));
    let note = match e.status {
        EntryStatus::Broken => " (broken)",
        EntryStatus::SourceMissing => " (source missing)",
        _ => "",
    };
    Line::from(vec![
        Span::styled(format!("  {} ", glyph), icon_style),
        Span::styled(
            pad(e.source.to_string_lossy().as_ref(), SRC_W),
            Style::new().fg(p.accent),
        ),
        Span::styled("→ ", Style::new().fg(p.dim)),
        Span::styled(
            e.target.to_string_lossy().to_string(),
            Style::new().fg(p.dim),
        ),
        Span::styled(note, icon_style),
    ])
}

fn detail_lines(detail: &ModDetailView, p: &Palette) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let group_style = Style::new().fg(p.dim).add_modifier(Modifier::BOLD);
    for group in &detail.groups {
        if let DetailLabel::Opt(name) = &group.label {
            lines.push(Line::from(Span::styled(format!("  {name}:"), group_style)));
        }
        for entry in &group.entries {
            lines.push(entry_line(entry, p));
        }
    }
    if detail.groups.is_empty() {
        lines.push(Line::from(Span::styled(
            "  (no entries)",
            Style::new().fg(p.dim),
        )));
    }
    if let Some(docs) = &detail.docs {
        if !docs.packages.is_empty() {
            lines.push(Line::from(Span::styled("  packages:", group_style)));
            for pk in &docs.packages {
                lines.push(Line::from(Span::styled(
                    format!("    {pk}"),
                    Style::new().fg(p.accent),
                )));
            }
        }
        if !docs.notes.is_empty() {
            lines.push(Line::from(Span::styled("  notes:", group_style)));
            for n in &docs.notes {
                lines.push(Line::from(Span::styled(
                    format!("    {n}"),
                    Style::new().fg(p.text),
                )));
            }
        }
    }
    lines
}

pub(super) fn draw_detail(
    f: &mut Frame,
    area: Rect,
    app: &AppState,
    rows: &[DisplayRow],
    detail: &Option<ModDetailView>,
    focused: bool,
    scroll: u16,
) {
    let p = Palette::dark();
    let header_style = Style::new().fg(p.accent).add_modifier(Modifier::BOLD);
    let dim = Style::new().fg(p.dim);

    let lines: Vec<Line> = match rows.get(app.cursor) {
        Some(row) if row.row_type == RowType::Stale => {
            let count = row.stale_count;
            vec![
                Line::from(Span::styled(
                    format!(" {}  ", row.label.trim()),
                    header_style,
                )),
                Line::from(Span::styled("  (config removed)", dim)),
                Line::from(Span::styled(
                    format!("  this sync removes {count} tracked files"),
                    dim,
                )),
            ]
        }
        Some(row) => match detail.as_ref().filter(|d| Some(&d.id) == row.id.as_ref()) {
            Some(detail) => {
                let mut lines = vec![Line::from(vec![
                    Span::styled(format!(" {}  ", detail.id), header_style),
                    Span::styled(
                        format!(
                            "({})",
                            if detail.enabled {
                                "enabled"
                            } else {
                                "disabled"
                            }
                        ),
                        dim,
                    ),
                ])];
                lines.extend(detail_lines(detail, &p));
                lines
            }
            None => vec![Line::from(Span::styled(" ─ select an item ─", dim))],
        },
        None => vec![Line::from(Span::styled(" ─ select an item ─", dim))],
    };

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .title(" Detail ")
                .borders(Borders::ALL)
                .border_style(if focused { p.focus() } else { p.border() }),
        )
        .scroll((scroll, 0))
        .wrap(Wrap { trim: false });
    f.render_widget(widget, area);
}
