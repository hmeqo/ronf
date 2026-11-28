use anyhow::Result;
use console::style;
use ronf_core::{
    RonfSvc,
    ids::{ModName, ProfileName},
    report::Outcome,
};

use crate::cli::{
    CommandOutput,
    args::{ProfileArgs, ProfileCommand},
    render,
};

pub fn run(args: ProfileArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let mut out: Vec<String> = Vec::new();
    let mut exit = 0u8;
    match args.command {
        ProfileCommand::Add { name, mods } => {
            let name = ProfileName::parse(&name).map_err(|e| anyhow::anyhow!("{e}"))?;
            let mods: Vec<ModName> = mods
                .into_iter()
                .map(|m| ModName::parse(&m).map_err(|e| anyhow::anyhow!("{e}")))
                .collect::<Result<_, _>>()?;
            anyhow::ensure!(!mods.is_empty(), "profile must name at least one mod");
            ronf.add_profile(&name, &mods)?;
            out.push(format!("profile {} created", style(name).green()));
        }
        ProfileCommand::Remove { name } => {
            let name = ProfileName::parse(&name).map_err(|e| anyhow::anyhow!("{e}"))?;
            ronf.remove_profile(&name)?;
            out.push(format!("profile {} removed", style(name).green()));
        }
        ProfileCommand::List => {
            let list = ronf.list_profiles();
            if list.is_empty() {
                out.push("(no profiles)".into());
            } else {
                for p in &list {
                    let mods = ronf.find_profile_mods(p);
                    out.push(format!("{}: {}", style(p).cyan().bold(), mods.join(", ")));
                }
            }
        }
        ProfileCommand::Apply(a) => {
            let mode = if a.add {
                ronf_core::ProfileApply::Add
            } else {
                ronf_core::ProfileApply::Replace
            };
            let name = ProfileName::parse(&a.name).map_err(|e| anyhow::anyhow!("{e}"))?;
            let report = ronf.apply_profile(&name, mode)?;

            out.push(format!(
                "{} profile {} {}",
                render::paint("✓", render::Tone::Green),
                render::paint(&a.name, render::Tone::Cyan),
                if a.add { "added" } else { "loaded" },
            ));
            for r in &report.actions {
                let (icon, tone) = render::outcome_icon(&r.outcome);
                let detail = match &r.outcome {
                    Outcome::Skipped(s) | Outcome::Failed(s) => Some(s.as_str()),
                    _ => None,
                };
                out.push(format!(
                    "{}{}",
                    render::IND1,
                    render::entry_line(
                        icon,
                        tone,
                        Some(&r.entry.id.to_string()),
                        r.entry.source.to_string_lossy().as_ref(),
                        r.entry.target.to_string_lossy().as_ref(),
                        detail
                    )
                ));
            }
            if report
                .actions
                .iter()
                .any(|a| matches!(a.outcome, Outcome::Failed(_)))
            {
                exit = 1;
            }
        }
    }
    Ok(CommandOutput::new(out, exit))
}
