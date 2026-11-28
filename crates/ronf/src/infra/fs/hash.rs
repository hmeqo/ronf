use std::{path::Path, time::UNIX_EPOCH};

use ronf_core::error::DomainError;
use walkdir::WalkDir;

/// Metadata-only directory fingerprint; same-size/same-mtime edits are invisible.
pub(super) fn hash_tree(root: &Path) -> Result<String, DomainError> {
    let mut items: Vec<_> = WalkDir::new(root)
        .min_depth(1)
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(DomainError::port)?;
    items.sort_by(|a, b| a.path().cmp(b.path()));

    let mut hasher = blake3::Hasher::new();
    for entry in items {
        let rel = entry
            .path()
            .strip_prefix(root)
            .expect("walkdir root must be a prefix of its entries");
        hasher.update(rel.as_os_str().as_encoded_bytes());
        let ft = entry.file_type();
        if ft.is_dir() {
            hasher.update(b"d");
        } else if ft.is_symlink() {
            hasher.update(b"l");
            if let Ok(dest) = entry.path().read_link() {
                hasher.update(dest.as_os_str().as_encoded_bytes());
            }
        } else {
            hasher.update(b"f");
            let md = entry.metadata().map_err(DomainError::port)?;
            hasher.update(&md.len().to_le_bytes());
            let mtime = md
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            hasher.update(&mtime.to_le_bytes());
        }
    }
    Ok(hasher.finalize().to_hex().to_string())
}
