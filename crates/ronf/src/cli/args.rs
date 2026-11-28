use clap::{Args, Parser, Subcommand};

#[derive(Args)]
pub struct InstallArgs {
    /// Mod name, optionally with part: "kde.konsole"
    pub name: Option<String>,
}

#[derive(Args)]
pub struct UninstallArgs {
    /// Mod name, optionally with part: "kde.konsole"
    pub name: Option<String>,
}

#[derive(Args)]
pub struct AddArgs {
    #[arg(short = 's', long = "symlink")]
    pub symlink: bool,
    #[arg(short = 'c', long = "copy")]
    pub copy: bool,
    #[arg(short = 'n', long = "name")]
    pub name: Option<String>,
    pub source: String,
    pub target: String,
}

#[derive(Args)]
pub struct RemoveArgs {
    /// Mod or part to remove, e.g. "kde" or "kde.konsole"
    pub name: Option<String>,
}

#[derive(Args)]
pub struct SyncArgs {
    /// Skip confirmation (for scripting).
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
    /// Print the plan and exit without applying it.
    #[arg(long = "plan")]
    pub plan: bool,
}

#[derive(Args)]
pub struct InfoArgs {
    /// Mod or part to show details for, e.g. "kde" or "kde.konsole"
    pub name: Option<String>,
}

#[derive(Args)]
pub struct ListArgs {
    #[arg(short = 'p', long = "profile")]
    pub profile: Option<String>,
    /// Only show installed mods
    #[arg(long = "installed")]
    pub installed: bool,
}

#[derive(Args)]
pub struct ApplyArgs {
    pub name: String,
    /// Add this profile's mods on top of current selections instead of replacing them.
    #[arg(long = "add")]
    pub add: bool,
}

#[derive(Args)]
pub struct ProfileArgs {
    #[command(subcommand)]
    pub command: ProfileCommand,
}

#[derive(clap::Subcommand)]
pub enum ProfileCommand {
    /// Create a profile from a list of mods
    Add {
        /// Profile name
        name: String,
        /// Mods to include in this profile
        mods: Vec<String>,
    },
    /// Delete a profile definition
    Remove {
        /// Profile name
        name: String,
    },
    /// List all profiles and their mods
    List,
    /// Apply a profile: switch (replace selections) or --add (merge on top)
    Apply(ApplyArgs),
}

#[derive(Parser)]
#[command(
    name = "ronf",
    version,
    about = "Declarative dotfiles sync manager",
    disable_help_subcommand = true,
    after_long_help = "\
Examples:
  ronf list                                List mods with install status
  ronf list --installed                    List only installed mods
  ronf info <mod>                          Show entries, status and docs for a mod
  ronf install <mod>                       Install a mod (link or copy its files)
  ronf uninstall <mod>                     Uninstall a mod and restore backups
  ronf profile apply <name>                Apply a named set of mods
  ronf sync                                Apply pending changes to the system
See 'ronf help <command>' for details."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize ronf in this directory
    Init,
    /// Declare an entry in ronf.toml
    Map(AddArgs),
    /// Declare and adopt existing files into repo
    Add(AddArgs),
    /// Remove a mod/part: uninstall its files and delete its declaration
    Remove(RemoveArgs),
    /// Install a mod/part (link or copy its files into place)
    Install(InstallArgs),
    /// Uninstall a mod/part (remove files, restore backups)
    Uninstall(UninstallArgs),
    /// Apply changes: install enabled, remove uninstalled
    Sync(SyncArgs),
    /// Show details for a mod/part: entries, status, docs
    Info(InfoArgs),
    /// List mods with install status (use 'info <mod>' for details)
    List(ListArgs),
    /// Manage named sets of mods
    Profile(ProfileArgs),
}
