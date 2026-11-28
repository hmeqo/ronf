use ratatui::style::{Color, Modifier, Style};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

#[derive(Debug, Clone, Copy)]
pub(super) struct Palette {
    pub accent: Color,
    pub text: Color,
    pub dim: Color,
    pub pending: Color,
    pub synced: Color,
    pub stale: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            accent: Color::Cyan,
            text: Color::White,
            dim: Color::DarkGray,
            pending: Color::Yellow,
            synced: Color::Green,
            stale: Color::Red,
        }
    }
    pub fn key(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }
    pub fn dim(&self) -> Style {
        Style::new().fg(self.dim)
    }
    pub fn badge(&self) -> Style {
        Style::new()
            .fg(Color::White)
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }
    pub fn focus(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }
    pub fn border(&self) -> Style {
        Style::new().fg(self.dim)
    }
    pub fn tone_color(&self, tone: crate::cli::render::Tone) -> Color {
        match tone {
            crate::cli::render::Tone::Green => self.synced,
            crate::cli::render::Tone::Yellow => self.pending,
            crate::cli::render::Tone::Red => self.stale,
            crate::cli::render::Tone::Dim => self.dim,
            crate::cli::render::Tone::Cyan => self.accent,
            crate::cli::render::Tone::Plain => self.text,
        }
    }
}

pub(super) fn pad(s: &str, width: usize) -> String {
    let w = UnicodeWidthStr::width(s);
    if w >= width {
        // 截断超宽文本；预留 1 列放省略号，避免无声截断。
        let mut out = String::with_capacity(width);
        let mut col: usize = 0;
        let mut cut = false;
        for c in s.chars() {
            let cw: usize = UnicodeWidthChar::width(c).unwrap_or(1);
            if col + cw > width.max(1) - 1 {
                cut = true;
                break;
            }
            out.push(c);
            col += cw;
        }
        if cut {
            out.push('…');
        }
        out
    } else {
        let mut out = String::with_capacity(width);
        out.push_str(s);
        for _ in 0..(width - w) {
            out.push(' ');
        }
        out
    }
}
