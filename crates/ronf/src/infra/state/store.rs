use std::{fs, path::PathBuf};

use ronf_core::{error::DomainError, ports::StateStore, state::StateSnapshot};

use super::{convert, raw::*};

#[derive(Debug)]
pub struct TomlStateRepo {
    path: PathBuf,
}

impl TomlStateRepo {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl StateStore for TomlStateRepo {
    fn load(&mut self) -> Result<StateSnapshot, DomainError> {
        let content = match fs::read_to_string(&self.path) {
            Ok(c) => c,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(StateSnapshot::default());
            }
            Err(e) => return Err(DomainError::port(e)),
        };
        let raw: Raw = toml::from_str(&content).map_err(DomainError::port)?;
        convert::to_snapshot(raw)
    }

    fn save(&mut self, snapshot: &StateSnapshot) -> Result<(), DomainError> {
        let raw = convert::to_raw(snapshot);
        let serialized = toml::to_string_pretty(&raw).map_err(DomainError::port)?;
        crate::infra::atomic::write_atomic(&self.path, &serialized)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use ronf_core::state::StateSnapshot;
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn missing_file_loads_empty() {
        let dir = TempDir::new().unwrap();
        let mut repo = TomlStateRepo::new(dir.path().join("state.toml"));
        assert_eq!(repo.load().unwrap(), StateSnapshot::default());
    }
}
