use ronf_core::{ReportView, report::Outcome};

use super::common::{IND1, Tone, diff_line, entry_line, outcome_icon, paint};

pub fn render_report(view: &ReportView) -> Vec<String> {
    let mut out = vec![format!(
        "\n═══════ {} ═══════",
        paint("ronf sync complete", Tone::Plain)
    )];
    for row in &view.rows {
        let (icon, tone) = outcome_icon(&row.outcome);
        let detail = match &row.outcome {
            Outcome::Skipped(reason) | Outcome::Failed(reason) => reason.clone(),
            other => other.label().to_string(),
        };
        out.push(format!(
            "{}{}",
            IND1,
            entry_line(
                icon,
                tone,
                None,
                &row.entry.source.to_string_lossy(),
                &row.entry.target.to_string_lossy(),
                Some(&detail)
            )
        ));
    }
    for d in &view.docs {
        out.push(String::new());
        out.push(format!(
            "{} {} {}",
            paint("📋", Tone::Dim),
            paint(&d.mod_name, Tone::Cyan),
            paint("docs changed", Tone::Dim)
        ));
        for line in &d.lines {
            out.push(format!("{}{}", IND1, diff_line(line.kind, &line.text)));
        }
    }
    for n in &view.notes {
        out.push(format!("{}{}  {}", IND1, paint("ℹ", Tone::Cyan), n));
    }
    out
}
