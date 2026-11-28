use anyhow::Result;
use ronf_core::{RonfSvc, ids::NodeId, report::Outcome};

use crate::cli::{CommandOutput, args::UninstallArgs, render};

pub fn run(args: UninstallArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let id = match &args.name {
        Some(name) => NodeId::try_from(name.as_str()).map_err(|e| anyhow::anyhow!("{e}"))?,
        None => {
            let installed: Vec<String> = ronf
                .installed_mods()
                .into_iter()
                .map(|m| m.to_string())
                .collect();
            anyhow::bail!(
                "specify a mod or opt to uninstall{}",
                if installed.is_empty() {
                    String::new()
                } else {
                    format!("\ninstalled: {}", installed.join(", "))
                }
            )
        }
    };

    let results = ronf.disable_node(&id)?;
    let removed = results
        .iter()
        .filter(|r| matches!(r.outcome, Outcome::Removed | Outcome::Restored))
        .count();
    let failures: Vec<_> = results
        .iter()
        .filter(|r| {
            !matches!(
                r.outcome,
                Outcome::Removed | Outcome::Restored | Outcome::AlreadySynced
            )
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    if failures.is_empty() {
        out.push(format!(
            "{} uninstalled {} entries for {}",
            render::paint("-", render::Tone::Yellow),
            removed,
            render::paint(&id, render::Tone::Cyan)
        ));
    } else {
        for r in &failures {
            let (icon, tone) = render::outcome_icon(&r.outcome);
            let reason = match &r.outcome {
                Outcome::Failed(s) | Outcome::Skipped(s) => s.clone(),
                other => other.to_string(),
            };
            out.push(format!(
                "{}{} {}: {}",
                render::IND1,
                render::paint(icon, tone),
                render::paint(&r.entry.id, tone),
                reason
            ));
        }
        out.push(format!(
            "{} uninstalled {} of {} entries for {}",
            render::paint("⚠", render::Tone::Yellow),
            removed,
            results.len(),
            render::paint(&id, render::Tone::Cyan)
        ));
    }
    let exit = if results
        .iter()
        .any(|r| matches!(r.outcome, Outcome::Failed(_)))
    {
        1
    } else {
        0
    };
    Ok(CommandOutput::new(out, exit))
}
