use std::path::{Path, PathBuf};

pub struct RonfLayout;

impl RonfLayout {
    pub const CONFIG_FILE: &'static str = "ronf.toml";
    pub const STATE_DIR: &'static str = ".ronf";
    pub const STATE_FILE: &'static str = "state.toml";
    pub const BACKUP_DIR: &'static str = "backup";

    pub fn config(repo: &Path) -> PathBuf {
        repo.join(Self::CONFIG_FILE)
    }
    pub fn state_file(repo: &Path) -> PathBuf {
        repo.join(Self::STATE_DIR).join(Self::STATE_FILE)
    }
    pub fn backup_dir(repo: &Path) -> PathBuf {
        repo.join(Self::STATE_DIR).join(Self::BACKUP_DIR)
    }
}
