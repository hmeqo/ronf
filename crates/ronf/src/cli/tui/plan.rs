use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};
use ronf_core::{
    PlanRow, PlanView,
    plan::{Annotation, SkipReason, Step},
};

use super::theme::Palette;

pub(super) fn draw_plan(
    f: &mut Frame,
    area: Rect,
    view: Option<&PlanView>,
    error: Option<&str>,
    focused: bool,
    scroll: u16,
) {
    let p = Palette::dark();
    let dim = Style::new().fg(p.dim);
    let accent = Style::new().fg(p.accent);

    if let Some(e) = error {
        let widget = Paragraph::new(format!(" ⚠ {e}"))
            .block(
                Block::default()
                    .title(" Plan ")
                    .borders(Borders::ALL)
                    .border_style(p.border()),
            )
            .wrap(Wrap { trim: false });
        f.render_widget(widget, area);
        return;
    }

    let mut lines: Vec<Line> = Vec::new();
    let docs = view.map(|v| v.docs.as_slice()).unwrap_or(&[]);
    let groups = view.map(|v| v.groups.as_slice()).unwrap_or(&[]);
    if groups.is_empty() && docs.is_empty() {
        lines.push(Line::from(Span::styled(" ─ all up to date ─", dim)));
    } else {
        for group in groups {
            lines.push(Line::from(vec![
                Span::styled(
                    format!(" {}", group.name),
                    Style::new().fg(p.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  ({}", group.kind.label()),
                    Style::new().fg(kind_color(&p, group.kind)),
                ),
                Span::styled(
                    format!(
                        " — {} {})",
                        group.entry_count,
                        entry_word(group.entry_count)
                    ),
                    dim,
                ),
            ]));
            for row in &group.actions {
                lines.push(plan_row(row, &p, "    "));
            }
            for part in &group.parts {
                lines.push(Line::from(vec![
                    Span::styled(format!("   {}", part.name), Style::new().fg(p.accent)),
                    Span::styled(
                        format!("  ({}", part.kind.label()),
                        Style::new().fg(kind_color(&p, part.kind)),
                    ),
                    Span::styled(
                        format!(
                            " — {} {})",
                            part.actions.len(),
                            entry_word(part.actions.len())
                        ),
                        dim,
                    ),
                ]));
                for row in &part.actions {
                    lines.push(plan_row(row, &p, "      "));
                }
            }
        }
        if !docs.is_empty() {
            lines.push(Line::from(Span::styled(
                " docs changed:".to_string(),
                accent,
            )));
            for d in docs {
                lines.push(Line::from(Span::styled(
                    format!("  {}  ", d.mod_name),
                    Style::new().fg(p.accent).add_modifier(Modifier::BOLD),
                )));
                for line in &d.lines {
                    let (prefix, style) = match line.kind {
                        ronf_core::report::DiffKind::Add => ("+", Style::new().fg(p.synced)),
                        ronf_core::report::DiffKind::Remove => ("-", Style::new().fg(p.stale)),
                        ronf_core::report::DiffKind::Context => (" ", Style::new().fg(p.text)),
                    };
                    lines.push(Line::from(Span::styled(
                        format!("    {prefix}{}", line.text),
                        style,
                    )));
                }
            }
        }
    }

    let n = groups.len() + groups.iter().map(|g| g.entry_count).sum::<usize>() + docs.len();
    let title = format!(
        " Plan {} ",
        if n == 0 {
            String::new()
        } else {
            format!("({n})")
        }
    );
    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .title(title)
                .borders(Borders::ALL)
                .border_style(if focused { p.focus() } else { p.border() }),
        )
        .scroll((scroll, 0))
        .wrap(Wrap { trim: false });
    f.render_widget(widget, area);
}

fn entry_word(n: usize) -> &'static str {
    if n == 1 { "entry" } else { "entries" }
}

fn kind_color(p: &Palette, kind: ronf_core::ChangeKind) -> ratatui::style::Color {
    match kind {
        ronf_core::ChangeKind::Install => p.synced,
        ronf_core::ChangeKind::Uninstall => p.stale,
        ronf_core::ChangeKind::Sync => p.pending,
    }
}

fn plan_row(row: &PlanRow, p: &Palette, indent: &str) -> Line<'static> {
    let (icon, color) = match &row.step {
        Step::Link | Step::Copy => {
            if row.annotation == Annotation::Update {
                (
                    if matches!(row.step, Step::Link) {
                        "~ symlink"
                    } else {
                        "~ copy"
                    },
                    p.pending,
                )
            } else {
                (
                    if matches!(row.step, Step::Link) {
                        "+ symlink"
                    } else {
                        "+ copy"
                    },
                    p.synced,
                )
            }
        }
        Step::Unlink | Step::Remove => ("-", p.stale),
        Step::Skip(SkipReason::UpToDate) => ("•", p.dim),
        Step::Skip(_) => ("◯ skip", p.pending),
    };
    let detail = match &row.step {
        Step::Skip(SkipReason::UpToDate) => String::new(),
        Step::Skip(reason) => format!("  ({reason})"),
        _ => match row.annotation {
            Annotation::Backup => "  (backup existing path)".to_string(),
            Annotation::Restore => "  (restore backup)".to_string(),
            _ => String::new(),
        },
    };
    Line::from(vec![
        Span::styled(format!("{indent}{icon}"), Style::new().fg(color)),
        Span::styled(
            format!("  {}", row.entry.source.to_string_lossy()),
            Style::new().fg(p.accent),
        ),
        Span::styled(
            format!("  →  {}", row.entry.target.to_string_lossy()),
            Style::new().fg(p.dim),
        ),
        Span::styled(detail, Style::new().fg(p.dim)),
    ])
}
