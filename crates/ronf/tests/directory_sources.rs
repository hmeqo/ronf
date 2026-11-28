//! Directory-source end-to-end behavior: backup, mirror, symlinks, metadata fingerprint.

use std::{path::Path, process::Command};

use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ronf")
}

fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run ronf");
    let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
    combined.push_str(&String::from_utf8_lossy(&out.stderr));
    (
        out.status.code().unwrap_or(-1),
        combined.trim_end_matches('\n').to_string(),
    )
}

fn repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join(".gitignore"), "target\n").unwrap();
    run(dir.path(), &["init"]);
    dir
}

fn target(dir: &Path, rel: &str) -> String {
    dir.join(rel).to_string_lossy().into_owned()
}

#[test]
fn copy_directory_backs_up_mirrors_and_reports_synced() {
    let dir = repo();
    std::fs::create_dir_all(dir.path().join("data/app")).unwrap();
    std::fs::write(dir.path().join("data/app/a.conf"), "NEW\n").unwrap();
    std::fs::create_dir_all(dir.path().join("target/out")).unwrap();
    std::fs::write(dir.path().join("target/out/a.conf"), "ORIGINAL\n").unwrap();
    std::fs::write(dir.path().join("target/out/extra.txt"), "EXTRA\n").unwrap();
    let tgt = target(dir.path(), "target/out");
    std::fs::write(
        dir.path().join("ronf.toml"),
        format!(
            "[mod.app]\nmode = \"copy\"\nentries = [{{ source = \"data/app\", target = \"{tgt}\" }}]\n"
        ),
    )
    .unwrap();

    let (code, out) = run(dir.path(), &["install", "app"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/out/a.conf")).unwrap(),
        "NEW\n"
    );
    assert!(dir.path().join(".ronf/backup/app/out/a.conf").is_file());
    assert_eq!(
        std::fs::read_to_string(dir.path().join(".ronf/backup/app/out/a.conf")).unwrap(),
        "ORIGINAL\n"
    );

    let (code, out) = run(dir.path(), &["list", "--installed"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ app  1 entry", "copy directory must be Synced");

    std::fs::remove_file(dir.path().join("data/app/a.conf")).unwrap();
    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 0, "{out}");
    assert!(
        !dir.path().join("target/out/a.conf").exists(),
        "mirror must remove files absent from the source"
    );
}

#[test]
fn copy_directory_recreates_symlinks_and_handles_symlinked_source() {
    let dir = repo();
    std::fs::create_dir_all(dir.path().join("data/real")).unwrap();
    std::fs::write(dir.path().join("data/real/a.conf"), "A\n").unwrap();
    std::os::unix::fs::symlink("a.conf", dir.path().join("data/real/link.conf")).unwrap();
    std::os::unix::fs::symlink("real", dir.path().join("data/link")).unwrap();
    let tgt = target(dir.path(), "target/out");
    std::fs::write(
        dir.path().join("ronf.toml"),
        format!(
            "[mod.link]\nmode = \"copy\"\nentries = [{{ source = \"data/link\", target = \"{tgt}\" }}]\n"
        ),
    )
    .unwrap();

    let (code, out) = run(dir.path(), &["install", "link"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/out/a.conf")).unwrap(),
        "A\n"
    );
    let mirrored = dir.path().join("target/out/link.conf");
    assert!(mirrored.is_symlink(), "mirror must recreate inner symlinks");
    assert_eq!(
        std::fs::read_link(&mirrored).unwrap(),
        std::path::PathBuf::from("a.conf")
    );
}

#[test]
fn symlink_mode_over_recorded_directory_is_blocked() {
    let dir = repo();
    std::fs::create_dir_all(dir.path().join("data/app")).unwrap();
    std::fs::write(dir.path().join("data/app/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/out");
    std::fs::write(
        dir.path().join("ronf.toml"),
        format!("[mod.app]\nentries = [{{ source = \"data/app\", target = \"{tgt}\" }}]\n"),
    )
    .unwrap();
    let (code, out) = run(dir.path(), &["install", "app"]);
    assert_eq!(code, 0, "{out}");
    assert!(dir.path().join("target/out").is_symlink());

    std::fs::remove_file(dir.path().join("target/out")).unwrap();
    std::fs::create_dir_all(dir.path().join("target/out")).unwrap();
    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("target is a directory in a symlink slot"),
        "got: {out}"
    );
}

#[test]
fn metadata_fingerprint_ignores_same_size_same_mtime_edits() {
    let dir = repo();
    std::fs::create_dir_all(dir.path().join("data/app")).unwrap();
    std::fs::write(dir.path().join("data/app/a.conf"), "AAAA\n").unwrap();
    let tgt = target(dir.path(), "target/out");
    std::fs::write(
        dir.path().join("ronf.toml"),
        format!(
            "[mod.app]\nmode = \"copy\"\nentries = [{{ source = \"data/app\", target = \"{tgt}\" }}]\n"
        ),
    )
    .unwrap();
    run(dir.path(), &["install", "app"]);

    let source = dir.path().join("data/app/a.conf");
    let original_time = std::fs::metadata(&source).unwrap().modified().unwrap();
    std::fs::write(&source, "BBBB\n").unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&source)
        .unwrap();
    file.set_times(std::fs::FileTimes::new().set_modified(original_time))
        .unwrap();
    drop(file);

    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓  Everything is already in sync");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/out/a.conf")).unwrap(),
        "AAAA\n",
        "metadata fingerprint intentionally does not read contents"
    );
}
