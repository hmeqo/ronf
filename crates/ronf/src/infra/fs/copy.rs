use std::{
    fs,
    path::{Path, PathBuf},
};

use ronf_core::error::DomainError;
use walkdir::WalkDir;

pub(super) fn mirror_dir(src: &Path, dst: &Path) -> Result<(), DomainError> {
    if dst.is_symlink() || dst.is_file() {
        fs::remove_file(dst).map_err(DomainError::port)?;
    }
    fs::create_dir_all(dst).map_err(DomainError::port)?;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Dir,
        File,
        Link,
    }
    fn kind(path: &Path) -> Option<Kind> {
        let md = fs::symlink_metadata(path).ok()?;
        if md.file_type().is_symlink() {
            Some(Kind::Link)
        } else if md.is_dir() {
            Some(Kind::Dir)
        } else {
            Some(Kind::File)
        }
    }
    fn rel(root: &Path, path: &Path) -> PathBuf {
        path.strip_prefix(root)
            .expect("walkdir root must be a prefix of its entries")
            .to_path_buf()
    }

    let mut desired: std::collections::HashMap<PathBuf, Kind> = std::collections::HashMap::new();
    for entry in WalkDir::new(src).min_depth(1) {
        let entry = entry.map_err(DomainError::port)?;
        let k = match entry.file_type() {
            ft if ft.is_dir() => Kind::Dir,
            ft if ft.is_symlink() => Kind::Link,
            _ => Kind::File,
        };
        desired.insert(rel(src, entry.path()), k);
    }

    let mut existing: Vec<(PathBuf, Kind, usize)> = WalkDir::new(dst)
        .min_depth(1)
        .into_iter()
        .map(|entry| {
            entry
                .map(|e| {
                    let k = kind(e.path()).unwrap_or(Kind::File);
                    let depth = e.path().components().count();
                    (rel(dst, e.path()), k, depth)
                })
                .map_err(DomainError::port)
        })
        .collect::<Result<_, _>>()?;
    existing.sort_by_key(|(path, _, depth)| (std::cmp::Reverse(*depth), path.clone()));
    for (path, existing_kind, _) in existing {
        let mismatch = desired.get(&path) != Some(&existing_kind);
        if mismatch {
            let full = dst.join(&path);
            match existing_kind {
                Kind::Dir => fs::remove_dir_all(&full).map_err(DomainError::port)?,
                Kind::File | Kind::Link => fs::remove_file(&full).map_err(DomainError::port)?,
            }
        }
    }

    for entry in WalkDir::new(src).min_depth(1) {
        let entry = entry.map_err(DomainError::port)?;
        let target = dst.join(rel(src, entry.path()));
        let ft = entry.file_type();
        if ft.is_dir() {
            fs::create_dir_all(&target).map_err(DomainError::port)?;
        } else if ft.is_symlink() {
            if target.is_symlink() || target.exists() {
                if target.is_dir() && !target.is_symlink() {
                    fs::remove_dir_all(&target).map_err(DomainError::port)?;
                } else {
                    fs::remove_file(&target).map_err(DomainError::port)?;
                }
            }
            let dest = entry.path().read_link().map_err(DomainError::port)?;
            std::os::unix::fs::symlink(&dest, &target).map_err(DomainError::port)?;
        } else {
            fs::copy(entry.path(), &target).map_err(DomainError::port)?;
        }
    }
    Ok(())
}
