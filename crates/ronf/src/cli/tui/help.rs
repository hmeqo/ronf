use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};

use super::theme::Palette;

pub(super) fn draw_help(f: &mut Frame, area: Rect) {
    let p = Palette::dark();
    let rows = [
        ("j/k/↑/↓", "move"),
        ("g / G", "jump to top / bottom"),
        ("Ctrl+d / Ctrl+u", "half-page scroll"),
        ("Space", "toggle (header = whole mod)"),
        ("h / l", "fold / unfold"),
        ("s", "sync"),
        ("p", "profile"),
        ("/", "search / filter"),
        ("?", "help"),
        ("Esc", "close overlay / clear search"),
        ("q", "quit"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(k, hint)| {
            Line::from(vec![
                Span::styled(format!("  {k:<15}"), p.key()),
                Span::styled(hint.to_string(), p.dim()),
            ])
        })
        .collect();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(" Esc close".to_string(), p.dim())));

    let w = 48u16.min(area.width.saturating_sub(2));
    let h = (rows.len() + 2) as u16;
    let rect = centered_rect(w, h, area);

    f.render_widget(Clear, rect);
    let panel = Paragraph::new(lines)
        .block(Block::default().title(" Help ").borders(Borders::ALL))
        .alignment(Alignment::Left);
    f.render_widget(panel, rect);
}

pub(super) fn centered_rect(w: u16, h: u16, area: Rect) -> Rect {
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w, h)
}
