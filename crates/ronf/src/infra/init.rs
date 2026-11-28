use std::{fs, path::Path};

use ronf_core::error::DomainError;

use crate::infra::layout::RonfLayout;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitignoreStatus {
    Missing,
    HasRonf,
    MissingRonf,
}

#[derive(Debug, Clone, Copy)]
pub struct InitReport {
    pub config_existed: bool,
    pub state_dir_existed: bool,
    pub gitignore: GitignoreStatus,
}

pub fn init_repo(repo_root: &Path) -> Result<InitReport, DomainError> {
    let config = RonfLayout::config(repo_root);
    let state_dir = repo_root.join(RonfLayout::STATE_DIR);
    let config_existed = config.exists();
    if !config_existed {
        fs::write(&config, "").map_err(DomainError::port)?;
    }
    let state_dir_existed = state_dir.exists();
    if !state_dir_existed {
        fs::create_dir_all(&state_dir).map_err(DomainError::port)?;
    }
    let gitignore = match fs::read_to_string(repo_root.join(".gitignore")) {
        Ok(content) if content.contains(".ronf") => GitignoreStatus::HasRonf,
        Ok(_) => GitignoreStatus::MissingRonf,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => GitignoreStatus::Missing,
        Err(e) => return Err(DomainError::port(e)),
    };
    Ok(InitReport {
        config_existed,
        state_dir_existed,
        gitignore,
    })
}
