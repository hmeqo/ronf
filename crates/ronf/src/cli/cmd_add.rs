use std::path::PathBuf;

use anyhow::Result;
use ronf_core::{
    RonfSvc,
    config::Entry,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
};

use crate::cli::{
    CommandOutput,
    args::AddArgs,
    cmd_map::{pick_mode, split_name},
    render,
};

pub fn run(args: AddArgs, ronf: &mut RonfSvc) -> Result<CommandOutput> {
    let (mod_name, part_name) = split_name(&args.name, &args.target)?;
    let mode = pick_mode(args.symlink, args.copy);
    let target_str = shellexpand::full(&args.target)?.into_owned();

    let entry = Entry {
        source: RepoPath(PathBuf::from(&args.source)),
        target: SystemPath(PathBuf::from(target_str.clone())),
        mode,
    };

    let report = ronf.adopt(&mod_name, part_name.as_ref(), &entry)?;
    let mut out: Vec<String> = Vec::new();
    if report.moved {
        out.push(format!(
            "{}moved {} → {}",
            render::IND1,
            render::paint(&args.target, render::Tone::Yellow),
            render::paint(&args.source, render::Tone::Cyan)
        ));
    }

    let action = match report.mode {
        SyncMode::Symlink => "symlink created",
        SyncMode::Copy => "copy done",
    };
    out.push(format!(
        "{}{}",
        render::IND1,
        render::paint(action, render::Tone::Green)
    ));
    out.push(format!(
        "{} added",
        render::paint(&mod_name, render::Tone::Green)
    ));
    Ok(CommandOutput::new(out, 0))
}
