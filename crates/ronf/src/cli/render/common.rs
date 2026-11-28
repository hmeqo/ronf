use console::style;
use ronf_core::{
    report::{DiffKind, Outcome},
    status::EntryStatus,
};

pub const IND1: &str = "  ";
pub const IND2: &str = "    ";
pub const IND3: &str = "      ";

#[derive(Debug, Clone, Copy)]
pub enum Tone {
    Green,
    Red,
    Yellow,
    Cyan,
    Dim,
    Plain,
}

pub fn paint(s: impl std::fmt::Display, tone: Tone) -> String {
    let s = s.to_string();
    match tone {
        Tone::Green => style(s).green().to_string(),
        Tone::Red => style(s).red().to_string(),
        Tone::Yellow => style(s).yellow().to_string(),
        Tone::Cyan => style(s).cyan().to_string(),
        Tone::Dim => style(s).dim().to_string(),
        Tone::Plain => s,
    }
}

pub fn entry_line(
    icon: &str,
    tone: Tone,
    mode: Option<&str>,
    source: &str,
    target: &str,
    detail: Option<&str>,
) -> String {
    let head = match mode {
        Some(m) => format!("{} {}", paint(icon, tone), paint(m, Tone::Dim)),
        None => paint(icon, tone),
    };
    let mut line = format!(
        "{head}  {}  →  {}",
        paint(source, Tone::Cyan),
        paint(target, Tone::Dim)
    );
    if let Some(d) = detail.filter(|d| !d.is_empty()) {
        line.push_str(&format!("  ({})", paint(d, Tone::Dim)));
    }
    line
}

pub fn diff_line(kind: DiffKind, text: &str) -> String {
    match kind {
        DiffKind::Add => paint(format!("+{text}"), Tone::Green),
        DiffKind::Remove => paint(format!("-{text}"), Tone::Red),
        DiffKind::Context => paint(format!(" {text}"), Tone::Dim),
    }
}

pub fn entry_icon(st: EntryStatus) -> (&'static str, Tone) {
    match st {
        EntryStatus::Synced => ("✓", Tone::Green),
        EntryStatus::Pending | EntryStatus::SourceMissing => ("◯", Tone::Yellow),
        EntryStatus::Broken => ("✗", Tone::Red),
        EntryStatus::Disabled => ("·", Tone::Dim),
    }
}

pub fn outcome_icon(outcome: &Outcome) -> (&'static str, Tone) {
    match outcome {
        Outcome::Linked | Outcome::Copied => ("✓", Tone::Green),
        Outcome::Restored => ("↩", Tone::Yellow),
        Outcome::Removed | Outcome::Unlinked => ("-", Tone::Red),
        Outcome::AlreadySynced => ("•", Tone::Dim),
        Outcome::Skipped(_) => ("◯", Tone::Yellow),
        Outcome::Failed(_) => ("✗", Tone::Red),
    }
}
