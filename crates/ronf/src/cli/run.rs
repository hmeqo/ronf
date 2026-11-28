use super::{
    args::*, assembly, cmd_add, cmd_info, cmd_init, cmd_install, cmd_list, cmd_map, cmd_profile,
    cmd_remove, cmd_sync, cmd_uninstall, output::CommandOutput, tui,
};

impl Cli {
    pub fn execute(self) -> anyhow::Result<u8> {
        let cwd = || std::env::current_dir();
        let out = match self.command {
            None => {
                tui::run_tui()?;
                CommandOutput::new(Vec::new(), 0)
            }
            Some(Commands::Init) => cmd_init::run()?,
            Some(Commands::Map(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_map::run(a, &mut ronf)?
            }
            Some(Commands::Add(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_add::run(a, &mut ronf)?
            }
            Some(Commands::Remove(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_remove::run(a, &mut ronf)?
            }
            Some(Commands::Install(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_install::run(a, &mut ronf)?
            }
            Some(Commands::Uninstall(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_uninstall::run(a, &mut ronf)?
            }
            Some(Commands::Sync(a)) => {
                let (mut ronf, _lock) = if a.plan {
                    (assembly::load(cwd()?)?, None)
                } else {
                    let (ronf, lock) = assembly::load_locked(cwd()?)?;
                    (ronf, Some(lock))
                };
                cmd_sync::run(a, &mut ronf)?
            }
            Some(Commands::Info(a)) => {
                let ronf = assembly::load(cwd()?)?;
                cmd_info::run(a, &ronf)?
            }
            Some(Commands::List(a)) => {
                let ronf = assembly::load(cwd()?)?;
                cmd_list::run(a, &ronf)?
            }
            Some(Commands::Profile(a)) => {
                let (mut ronf, _lock) = assembly::load_locked(cwd()?)?;
                cmd_profile::run(a, &mut ronf)?
            }
        };
        if !out.lines.is_empty() {
            println!("{}", out.lines.join("\n"));
        }
        Ok(out.exit)
    }
}
