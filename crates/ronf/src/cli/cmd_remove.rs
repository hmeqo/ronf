use anyhow::Result;
use ronf_core::{RonfSvc, ids::NodeId};

use crate::cli::{CommandOutput, args::RemoveArgs, render};

pub fn run(args: RemoveArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let id = match &args.name {
        Some(name) => NodeId::try_from(name.as_str()).map_err(|e| anyhow::anyhow!("{e}"))?,
        None => anyhow::bail!(
            "specify a mod or opt to remove; available: {}",
            declared_mods(ronf).join(", ")
        ),
    };
    ensure_exists(ronf, &id)?;

    let report = ronf.remove_node(&id)?;
    let restored = report.restored;

    let mut out = vec![format!(
        "{} removed {}",
        render::paint("-", render::Tone::Yellow),
        render::paint(id.to_string(), render::Tone::Cyan)
    )];
    if restored > 0 {
        out.push(format!(
            "{}  restored {} entries",
            render::IND1,
            render::paint(restored.to_string(), render::Tone::Green)
        ));
    }
    let exit = if report.failed > 0 { 1 } else { 0 };
    Ok(CommandOutput::new(out, exit))
}

fn declared_mods(ronf: &RonfSvc) -> Vec<String> {
    ronf.mods().map(|m| m.name.to_string()).collect()
}

fn ensure_exists(ronf: &RonfSvc, id: &NodeId) -> Result<()> {
    if !ronf.config().node_exists(id) {
        anyhow::bail!("no such mod or opt: {}", id);
    }
    Ok(())
}
