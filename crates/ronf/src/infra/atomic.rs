use std::fs;

use ronf_core::error::DomainError;

pub(crate) fn write_atomic(path: &std::path::Path, contents: &str) -> Result<(), DomainError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(DomainError::port)?;
    }
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().ok_or_else(|| {
            DomainError::port(std::io::Error::other("config path has no parent"))
        })?)
        .map_err(DomainError::port)?;
    use std::io::Write;
    tmp.write_all(contents.as_bytes())
        .map_err(DomainError::port)?;
    tmp.as_file().sync_all().map_err(DomainError::port)?;
    tmp.persist(path).map_err(|e| DomainError::port(e.error))?;
    let dir = std::fs::File::open(
        path.parent()
            .ok_or_else(|| DomainError::port(std::io::Error::other("path has no parent")))?,
    )
    .map_err(DomainError::port)?;
    dir.sync_all().map_err(DomainError::port)?;
    Ok(())
}
