use std::{fs, path::PathBuf};

use ronf::infra::fs::LocalFileSystem;
use ronf_core::{
    paths::{RepoPath, SystemPath},
    ports::{FsRead, FsWrite},
};
use tempfile::TempDir;

#[test]
fn symlinked_parent_directory_is_not_blocked() {
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("real")).unwrap();
    std::os::unix::fs::symlink("real", dir.path().join("link")).unwrap();
    let fs_impl = LocalFileSystem::new(dir.path().to_path_buf());
    assert!(
        !fs_impl
            .target_parent_blocked(&SystemPath(dir.path().join("link/a.conf")))
            .unwrap()
    );
}

#[test]
fn file_source_replaces_a_symlink_target_without_writing_through_it() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("src"), "FILE\n").unwrap();
    fs::write(dir.path().join("sibling"), "SIBLING\n").unwrap();
    std::os::unix::fs::symlink("sibling", dir.path().join("dst")).unwrap();
    let fs_impl = LocalFileSystem::new(dir.path().to_path_buf());

    fs_impl
        .copy_tree(
            &RepoPath(PathBuf::from("src")),
            &SystemPath(dir.path().join("dst")),
        )
        .unwrap();

    assert!(!dir.path().join("dst").is_symlink());
    assert_eq!(
        fs::read_to_string(dir.path().join("dst")).unwrap(),
        "FILE\n"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("sibling")).unwrap(),
        "SIBLING\n",
        "copy must replace the link, not write through it"
    );
}

#[test]
fn file_source_replaces_a_directory_target() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("src"), "FILE\n").unwrap();
    fs::create_dir(dir.path().join("dst")).unwrap();
    fs::write(dir.path().join("dst/old"), "OLD\n").unwrap();
    let fs_impl = LocalFileSystem::new(dir.path().to_path_buf());
    fs_impl
        .copy_tree(
            &RepoPath(PathBuf::from("src")),
            &SystemPath(dir.path().join("dst")),
        )
        .unwrap();
    assert_eq!(
        fs::read_to_string(dir.path().join("dst")).unwrap(),
        "FILE\n"
    );
}
