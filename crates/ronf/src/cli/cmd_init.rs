use anyhow::Result;

use crate::{
    cli::{CommandOutput, render},
    infra::init::{GitignoreStatus, init_repo},
};

pub fn run() -> Result<CommandOutput> {
    let repo_root = std::env::current_dir()?;
    let report = init_repo(&repo_root)?;

    let mut out: Vec<String> = Vec::new();
    if report.config_existed {
        out.push(format!(
            "{}{} already initialized (ronf.toml exists)",
            render::IND1,
            render::paint("✓", render::Tone::Green)
        ));
    } else {
        out.push(format!(
            "{}{} ronf.toml created",
            render::IND1,
            render::paint("✓", render::Tone::Green)
        ));
    }

    if report.state_dir_existed {
        out.push(format!(
            "{}{} .ronf/ already exists",
            render::IND1,
            render::paint("✓", render::Tone::Green)
        ));
    } else {
        out.push(format!(
            "{}{} .ronf/ directory created",
            render::IND1,
            render::paint("✓", render::Tone::Green)
        ));
    }

    match report.gitignore {
        GitignoreStatus::MissingRonf => out.push(format!(
            "{}{} .gitignore exists but missing .ronf/ — you may want to add it",
            render::IND1,
            render::paint("ℹ", render::Tone::Yellow)
        )),
        GitignoreStatus::Missing => out.push(format!(
            "{}{} no .gitignore — consider adding '.ronf/' to .gitignore",
            render::IND1,
            render::paint("ℹ", render::Tone::Yellow)
        )),
        GitignoreStatus::HasRonf => {}
    }

    out.push(String::new());
    out.push(render::paint("Next steps:", render::Tone::Plain));
    let steps: [(&str, &str, &str); 4] = [
        (
            "1.",
            "ronf map -s data/config/kitty ~/.config/kitty",
            "Register a config",
        ),
        ("2.", "ronf list", "See all entries"),
        ("3.", "ronf sync", "Sync to system"),
        ("4.", "ronf --help", "See all commands"),
    ];
    for (n, cmd, desc) in steps {
        out.push(format!(
            "{}{}  {}    {}",
            render::IND1,
            render::paint(n, render::Tone::Cyan),
            render::paint(cmd, render::Tone::Plain),
            render::paint(desc, render::Tone::Dim)
        ));
    }

    Ok(CommandOutput::new(out, 0))
}
