use std::path::PathBuf;

use anyhow::Result;
use ronf_core::{
    RonfSvc,
    config::Entry,
    ids::{ModName, OptName},
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
};

use crate::cli::{CommandOutput, args::AddArgs, render};

pub fn run(args: AddArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let (mod_name, part_name) = split_name(&args.name, &args.target)?;
    let mode = pick_mode(args.symlink, args.copy);

    let entry = Entry {
        source: RepoPath(PathBuf::from(&args.source)),
        target: SystemPath(PathBuf::from(shellexpand::full(&args.target)?.into_owned())),
        mode,
    };

    ronf.add_entry(&mod_name, part_name.as_ref(), &entry)?;

    let part_info = match &part_name {
        Some(p) => format!(".{}", p),
        None => String::new(),
    };
    let out = [
        format!(
            "{} {} mapped",
            render::paint("✓", render::Tone::Green),
            render::paint(format!("{}{}", mod_name, part_info), render::Tone::Plain)
        ),
        format!(
            "{}{}  →  {}",
            render::IND1,
            render::paint(&args.source, render::Tone::Dim),
            render::paint(&args.target, render::Tone::Dim)
        ),
    ];
    Ok(CommandOutput::new(out.to_vec(), 0))
}

pub fn split_name(
    name: &Option<String>,
    target: &str,
) -> anyhow::Result<(ModName, Option<OptName>)> {
    match name {
        Some(n) => match ronf_core::ids::NodeId::try_from(n.as_str())
            .map_err(|e| anyhow::anyhow!("{e}"))?
        {
            ronf_core::ids::NodeId::Mod(m) => Ok((m, None)),
            ronf_core::ids::NodeId::Opt(m, o) => Ok((m, Some(o))),
        },
        None => {
            let base = PathBuf::from(target)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "config".to_string());
            Ok((ModName::from(base), None))
        }
    }
}

pub fn pick_mode(symlink: bool, copy: bool) -> Option<SyncMode> {
    if symlink {
        Some(SyncMode::Symlink)
    } else if copy {
        Some(SyncMode::Copy)
    } else {
        None
    }
}
