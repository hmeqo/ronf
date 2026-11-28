use anyhow::Result;
use ronf_core::{ListFilter, RonfSvc, ids::ProfileName};

use crate::cli::{CommandOutput, args::ListArgs, render};

pub fn run(args: ListArgs, ronf: &RonfSvc) -> Result<CommandOutput> {
    let intent = ronf.current_intent();
    let filter = ListFilter {
        profile: args.profile.as_ref().map(|p| ProfileName::from(p.as_str())),
        installed_only: args.installed,
    };
    let view = ronf.list_view(&intent, &filter);

    if view.rows.is_empty() {
        return Ok(CommandOutput::new(vec!["(empty)".into()], 0));
    }

    let mut out: Vec<String> = Vec::new();
    for row in &view.rows {
        let (icon, tone) = render::entry_icon(row.status);
        let tag_str = if row.tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", row.tags.join(", "))
        };
        let count_str = if row.entry_count == 1 {
            "1 entry".to_string()
        } else {
            format!("{} entries", row.entry_count)
        };
        out.push(format!(
            "{} {}{}  {}",
            render::paint(icon, tone),
            render::paint(&row.name, render::Tone::Cyan),
            render::paint(tag_str, render::Tone::Dim),
            render::paint(count_str, render::Tone::Dim),
        ));
        if !row.opts.is_empty() {
            let names: Vec<_> = row
                .opts
                .iter()
                .map(|name| render::paint(&name.name, render::Tone::Green))
                .collect();
            out.push(format!("{}{}", render::IND1, names.join(", ")));
        }
    }
    Ok(CommandOutput::new(out, 0))
}
