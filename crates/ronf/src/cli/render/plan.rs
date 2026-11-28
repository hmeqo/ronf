use ronf_core::{
    ChangeKind, PlanRow, PlanView,
    plan::{Annotation, SkipReason, Step},
};

use super::common::{IND1, IND2, IND3, Tone, diff_line, entry_line, paint};

fn kind_tone(kind: ChangeKind) -> Tone {
    match kind {
        ChangeKind::Install => Tone::Green,
        ChangeKind::Uninstall => Tone::Red,
        ChangeKind::Sync => Tone::Yellow,
    }
}

fn change_suffix(kind: ChangeKind, count: usize) -> String {
    let word = if count == 1 { "entry" } else { "entries" };
    format!(
        "({} — {} {})",
        paint(kind.label(), kind_tone(kind)),
        count,
        word
    )
}

pub fn module_header(name: &str, kind: ChangeKind, count: usize) -> String {
    format!(
        "{IND1}{}  {}",
        paint(name, Tone::Cyan),
        change_suffix(kind, count)
    )
}

pub fn part_header(name: &str, kind: ChangeKind, count: usize) -> String {
    format!(
        "{IND2}{}  {}",
        paint(name, Tone::Cyan),
        change_suffix(kind, count)
    )
}

pub fn group_header(count: usize, label: &str, tone: Tone) -> String {
    format!(
        "{IND1}{} {}:",
        paint(count, tone),
        paint(label, Tone::Plain)
    )
}

pub fn plan_row_line(row: &PlanRow) -> String {
    let e = &row.entry;
    let source = e.source.to_string_lossy();
    let target = e.target.to_string_lossy();
    let annotation = match row.annotation {
        Annotation::Backup => Some("backup existing path"),
        Annotation::Restore => Some("restore backup"),
        _ => None,
    };
    match &row.step {
        Step::Link => entry_line(
            if row.annotation == Annotation::Update {
                "~ symlink"
            } else {
                "+ symlink"
            },
            if row.annotation == Annotation::Update {
                Tone::Yellow
            } else {
                Tone::Green
            },
            None,
            &source,
            &target,
            annotation,
        ),
        Step::Copy => entry_line(
            if row.annotation == Annotation::Update {
                "~ copy"
            } else {
                "+ copy"
            },
            if row.annotation == Annotation::Update {
                Tone::Yellow
            } else {
                Tone::Green
            },
            None,
            &source,
            &target,
            annotation,
        ),
        Step::Unlink | Step::Remove => {
            entry_line("-", Tone::Red, None, &source, &target, annotation)
        }
        Step::Skip(SkipReason::UpToDate) => {
            entry_line("•", Tone::Dim, None, &source, &target, None)
        }
        Step::Skip(reason) => entry_line(
            "◯ skip",
            Tone::Yellow,
            None,
            &source,
            &target,
            Some(&reason.to_string()),
        ),
    }
}

pub fn render_plan(view: &PlanView) -> Vec<String> {
    let mut out = vec![String::new(), paint("Changes by module:", Tone::Plain)];
    for group in &view.groups {
        out.push(module_header(
            group.name.as_ref(),
            group.kind,
            group.entry_count,
        ));
        for row in &group.actions {
            out.push(format!("{}{}", IND2, plan_row_line(row)));
        }
        for part in &group.parts {
            out.push(part_header(
                part.name.as_ref(),
                part.kind,
                part.actions.len(),
            ));
            for row in &part.actions {
                out.push(format!("{}{}", IND3, plan_row_line(row)));
            }
        }
    }
    if !view.docs.is_empty() {
        out.push(group_header(view.docs.len(), "docs changed", Tone::Plain));
        for d in &view.docs {
            out.push(format!("{}{}", IND2, paint(&d.mod_name, Tone::Cyan)));
            for line in &d.lines {
                out.push(format!("{}{}", IND2, diff_line(line.kind, &line.text)));
            }
        }
    }
    out
}
