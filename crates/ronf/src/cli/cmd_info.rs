use anyhow::Result;
use ronf_core::{DetailLabel, RonfSvc, ids::NodeId};

use crate::cli::{CommandOutput, args::InfoArgs, render};

pub fn run(args: InfoArgs, ronf: &RonfSvc) -> Result<CommandOutput> {
    let id = match &args.name {
        Some(name) => NodeId::try_from(name.as_str()).map_err(|e| anyhow::anyhow!("{e}"))?,
        None => anyhow::bail!(
            "specify a mod or opt to show; available: {}",
            declared_mods(ronf).join(", ")
        ),
    };

    if !ronf.config().node_exists(&id) {
        anyhow::bail!("no such mod or opt: {id}");
    }
    let intent = ronf.current_intent();
    let view = ronf.mod_detail(&id, &intent)?;

    let mut out = vec![format!(
        "{} ({})",
        render::paint(&view.id, render::Tone::Cyan),
        if view.enabled { "enabled" } else { "disabled" }
    )];

    if view.groups.is_empty() {
        out.push(format!("{}(no entries)", render::IND2));
    }
    for group in &view.groups {
        if let DetailLabel::Opt(name) = &group.label {
            out.push(format!(
                "{}{}:",
                render::IND1,
                render::paint(name, render::Tone::Green)
            ));
        }
        if group.entries.is_empty() {
            out.push(format!("{}(no entries)", render::IND2));
        }
        for entry in &group.entries {
            let (icon, tone) = render::entry_icon(entry.status);
            out.push(format!(
                "{}{}",
                render::IND2,
                render::entry_line(
                    icon,
                    tone,
                    None,
                    &entry.source.to_string_lossy(),
                    &entry.target.to_string_lossy(),
                    None
                )
            ));
        }
    }

    if let Some(docs) = &view.docs {
        if !docs.packages.is_empty() {
            out.push(format!(
                "{}{} {}",
                render::IND1,
                render::paint("packages:", render::Tone::Plain),
                render::paint(docs.packages.join(", "), render::Tone::Cyan)
            ));
        }
        if !docs.notes.is_empty() {
            out.push(format!(
                "{}{}",
                render::IND1,
                render::paint("notes:", render::Tone::Plain)
            ));
            for note in &docs.notes {
                out.push(format!(
                    "{}{}",
                    render::IND2,
                    render::paint(note, render::Tone::Dim)
                ));
            }
        }
    }

    Ok(CommandOutput::new(out, 0))
}

fn declared_mods(ronf: &ronf_core::RonfSvc) -> Vec<String> {
    ronf.mods().map(|m| m.name.to_string()).collect()
}
