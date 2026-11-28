use std::{fs, path::PathBuf, time::SystemTime};

use ronf_core::{error::DomainError, ports::ConfigWatch};

pub struct TomlConfigWatch {
    path: PathBuf,
}

impl TomlConfigWatch {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl ConfigWatch for TomlConfigWatch {
    fn modified(&self) -> Result<Option<SystemTime>, DomainError> {
        match fs::metadata(&self.path) {
            Ok(m) => Ok(m.modified().ok()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(DomainError::port(e)),
        }
    }
}
