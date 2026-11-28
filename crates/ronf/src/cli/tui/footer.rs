use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
};
use ronf_core::Counts;

use super::{
    state::{AppState, LastResult, Overlay, ViewData},
    theme::Palette,
};

pub(super) fn draw_footer(
    f: &mut Frame,
    area: Rect,
    counts: Counts,
    app: &AppState,
    view: &ViewData,
) {
    let line = match &app.last_result {
        Some(r) => result_line(r),
        None => status_line(counts, app, view),
    };
    // 不用 Block 边框——TOP 边框会在右侧空余处画出横线。
    f.render_widget(line, Rect::new(area.x, area.y, area.width, 1));
}

fn result_line(r: &LastResult) -> Line<'static> {
    let p = Palette::dark();
    let (text, style) = match r {
        LastResult::SyncOk(m) => (m.clone(), Style::new().fg(p.synced)),
        LastResult::SyncFailed(m) => (
            m.clone(),
            Style::new().fg(p.stale).add_modifier(Modifier::BOLD),
        ),
        LastResult::Info(m) => (m.clone(), Style::new().fg(p.accent)),
    };
    Line::from(Span::styled(format!(" {text} "), style))
}

fn status_line(counts: Counts, app: &AppState, view: &ViewData) -> Line<'static> {
    let p = Palette::dark();
    let key = p.key();
    let dim = p.dim();
    let mut spans: Vec<Span<'static>> = Vec::new();
    spans.push(Span::raw(" ")); // 左侧统一边距，避免挨着主面板边框

    if app.overlay == Overlay::Search {
        spans.push(Span::styled(format!(" /{} ", app.filter), key));
        spans.push(Span::styled(" search ", dim));
    } else if let Some(pr) = &view.active_profile {
        spans.push(Span::styled(format!("{} ", pr), p.badge()));
        spans.push(Span::raw("  "));
    }

    if counts.to_sync > 0 {
        spans.push(Span::styled(
            format!("◯{}", counts.to_sync),
            Style::new().fg(p.pending),
        ));
        spans.push(Span::styled(" to sync ", dim));
    }
    spans.push(Span::styled(
        format!("✓{}", counts.synced),
        Style::new().fg(p.synced),
    ));
    spans.push(Span::styled(" synced ", dim));
    if counts.stale > 0 {
        spans.push(Span::styled(
            format!("✗{}", counts.stale),
            Style::new().fg(p.stale),
        ));
        spans.push(Span::styled(" stale ", dim));
    }

    spans.push(Span::raw("  "));
    if app.overlay == Overlay::Profiles {
        for (k, hint) in [("Enter", "switch"), ("a", "add"), ("Esc", "close")] {
            spans.push(Span::styled(k, key));
            spans.push(Span::styled(format!(" {hint}  "), dim));
        }
    } else if app.overlay == Overlay::Search {
        spans.push(Span::styled("Esc", key));
        spans.push(Span::styled(" clear  ", dim));
        spans.push(Span::styled("Enter", key));
        spans.push(Span::styled(" done", dim));
    } else {
        for (k, hint) in [
            ("j/k", "move"),
            ("Space", "toggle"),
            ("h/l", "fold"),
            ("Tab", "panel"),
            ("s", "sync"),
            ("p", "profile"),
            ("?", "help"),
        ] {
            spans.push(Span::styled(k, key));
            spans.push(Span::styled(format!(" {hint}  "), dim));
        }
        spans.push(Span::styled("q", key));
        spans.push(Span::styled(" quit", dim));
    }

    Line::from(spans)
}
