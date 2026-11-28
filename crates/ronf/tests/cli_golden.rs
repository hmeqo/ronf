//! Golden tests for the CLI's observable output and exit codes.
//!
//! Each test pins one contract of the current CLI. A deliberate behavior change
//! updates the test in the same commit; any other diff is a regression.

use std::{path::Path, process::Command};

use tempfile::TempDir;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_ronf")
}

/// Run the CLI in `dir`; returns (exit code, stdout+stderr with the final newline trimmed).
fn run(dir: &Path, args: &[&str]) -> (i32, String) {
    let out = Command::new(bin())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run ronf");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let mut combined = String::from(stdout);
    combined.push_str(&stderr);
    let code = out.status.code().unwrap_or(-1);
    (code, combined.trim_end_matches('\n').to_string())
}

/// Empty repo with a `.gitignore` that does not yet mention `.ronf`.
fn repo() -> TempDir {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join(".gitignore"), "target\n").unwrap();
    dir
}

fn init(dir: &Path) {
    let (code, out) = run(dir, &["init"]);
    assert_eq!(code, 0);
    assert_eq!(out, INIT);
}

const INIT: &str = "  ✓ ronf.toml created
  ✓ .ronf/ directory created
  ℹ .gitignore exists but missing .ronf/ — you may want to add it

Next steps:
  1.  ronf map -s data/config/kitty ~/.config/kitty    Register a config
  2.  ronf list    See all entries
  3.  ronf sync    Sync to system
  4.  ronf --help    See all commands";

const INIT_AGAIN: &str = "  ✓ already initialized (ronf.toml exists)
  ✓ .ronf/ already exists
  ℹ .gitignore exists but missing .ronf/ — you may want to add it

Next steps:
  1.  ronf map -s data/config/kitty ~/.config/kitty    Register a config
  2.  ronf list    See all entries
  3.  ronf sync    Sync to system
  4.  ronf --help    See all commands";

fn target(dir: &Path, rel: &str) -> String {
    dir.join(rel).to_string_lossy().into_owned()
}

#[test]
fn init_is_idempotent() {
    let dir = repo();
    init(dir.path());
    let (code, out) = run(dir.path(), &["init"]);
    assert_eq!(code, 0);
    assert_eq!(out, INIT_AGAIN);
}

#[test]
fn map_list_info_install_sync_uninstall() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");

    let (code, out) = run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("✓ a mapped\n  data/a.conf  →  {tgt}"));

    let (code, out) = run(dir.path(), &["list"]);
    assert_eq!(code, 0);
    assert_eq!(out, "· a  1 entry");

    let (code, out) = run(dir.path(), &["info", "a"]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("a (disabled)\n    ·  data/a.conf  →  {tgt}"));

    let (code, out) = run(dir.path(), &["install", "a"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ installed 1 entries for a");
    assert!(dir.path().join("target/a.conf").is_symlink());

    let (code, out) = run(dir.path(), &["list", "--installed"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ a  1 entry");

    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓  Everything is already in sync");

    let (code, out) = run(dir.path(), &["uninstall", "a"]);
    assert_eq!(code, 0);
    assert_eq!(out, "- uninstalled 1 entries for a");

    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓  Everything is already in sync");
}

#[test]
fn copy_mode_backs_up_and_restores() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/b.conf"), "B\n").unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/b.conf"), "ORIG\n").unwrap();
    let tgt = target(dir.path(), "target/b.conf");

    let (code, out) = run(dir.path(), &["map", "-c", "-n", "b", "data/b.conf", &tgt]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("✓ b mapped\n  data/b.conf  →  {tgt}"));

    let (code, out) = run(dir.path(), &["install", "b"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ installed 1 entries for b");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/b.conf")).unwrap(),
        "B\n"
    );
    assert!(dir.path().join(".ronf/backup/b/b.conf").is_file());

    let (code, out) = run(dir.path(), &["uninstall", "b"]);
    assert_eq!(code, 0);
    assert_eq!(out, "- uninstalled 1 entries for b");
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/b.conf")).unwrap(),
        "ORIG\n"
    );
}

#[test]
fn profile_flow() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);

    let (code, out) = run(dir.path(), &["profile", "add", "p", "a"]);
    assert_eq!(code, 0);
    assert_eq!(out, "profile p created");

    let (code, out) = run(dir.path(), &["profile", "list"]);
    assert_eq!(code, 0);
    assert_eq!(out, "p: a");

    let (code, out) = run(dir.path(), &["profile", "apply", "p"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!("✓ profile p loaded\n  ✓ a  data/a.conf  →  {tgt}")
    );
    assert!(dir.path().join("target/a.conf").is_symlink());

    let (code, out) = run(dir.path(), &["list", "--installed"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ a  1 entry");

    let (code, out) = run(dir.path(), &["profile", "apply", "--add", "p"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!("✓ profile p added\n  • a  data/a.conf  →  {tgt}")
    );
}

#[test]
fn plan_only_prints_plan_and_does_not_apply() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);
    run(dir.path(), &["install", "a"]);
    std::fs::remove_file(dir.path().join("target/a.conf")).unwrap();

    let (code, out) = run(dir.path(), &["sync", "--plan"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!(
            "\nChanges by module:\n  a  (sync — 1 entry)\n    ~ symlink  data/a.conf  →  {tgt}\n(plan only — nothing applied)"
        )
    );
    assert!(!dir.path().join("target/a.conf").exists());
}

#[test]
fn fully_synced_plan_reports_up_to_date() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);
    run(dir.path(), &["install", "a"]);

    let (code, out) = run(dir.path(), &["sync", "--plan"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓  Everything is already in sync");
}

#[test]
fn missing_source_is_visible_and_exits_zero() {
    let dir = repo();
    init(dir.path());
    let tgt = target(dir.path(), "target/m.conf");
    run(dir.path(), &["map", "-n", "m", "data/missing.conf", &tgt]);

    let (code, out) = run(dir.path(), &["install", "m"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "  ◯ m: source missing\n⚠ installed 0 of 1 entries for m"
    );

    let (code, out) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!(
            "\nChanges by module:\n  m  (sync — 1 entry)\n    ◯ skip  data/missing.conf  →  {tgt}  (source missing)\n\n═══════ ronf sync complete ═══════\n  ◯  data/missing.conf  →  {tgt}  (source missing)"
        )
    );

    let (code, out) = run(dir.path(), &["list", "--installed"]);
    assert_eq!(code, 0);
    assert_eq!(out, "◯ m  1 entry");
}

#[test]
fn blocked_parent_is_visible_and_exits_one() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    std::fs::write(dir.path().join("blocker"), "x").unwrap();
    let tgt = target(dir.path(), "blocker/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);

    let (code, out) = run(dir.path(), &["install", "a"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        format!(
            "  ✗ a: target parent {} is a file, remove it or rename to a directory\n⚠ installed 0 of 1 entries for a",
            dir.path().join("blocker").display()
        )
    );

    let (code, _) = run(dir.path(), &["sync", "--yes"]);
    assert_eq!(code, 1);
}

#[test]
fn occupied_backup_slot_aborts_the_entry() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/b.conf"), "B\n").unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/b.conf"), "ORIG\n").unwrap();
    std::fs::create_dir_all(dir.path().join(".ronf/backup/b")).unwrap();
    std::fs::write(dir.path().join(".ronf/backup/b/b.conf"), "OLD\n").unwrap();
    let tgt = target(dir.path(), "target/b.conf");
    run(dir.path(), &["map", "-c", "-n", "b", "data/b.conf", &tgt]);

    let (code, out) = run(dir.path(), &["install", "b"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        format!(
            "  ✗ b: backup failed: backup slot occupied at {} — remove it or clean .ronf/backup/<id>/ to skip restoring\n⚠ installed 0 of 1 entries for b",
            dir.path().join(".ronf/backup/b/b.conf").display()
        )
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/b.conf")).unwrap(),
        "ORIG\n"
    );
}

#[test]
fn add_moves_file_and_enables_the_entry() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/a.conf"), "SYS\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");

    let (code, out) = run(dir.path(), &["add", "-n", "a", "data/a.conf", &tgt]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!("  moved {tgt} → data/a.conf\n  symlink created\na added")
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("data/a.conf")).unwrap(),
        "SYS\n"
    );
    assert!(dir.path().join("target/a.conf").is_symlink());

    let (code, out) = run(dir.path(), &["list", "--installed"]);
    assert_eq!(code, 0);
    assert_eq!(out, "✓ a  1 entry");

    let (code, out) = run(dir.path(), &["info", "a"]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("a (enabled)\n    ✓  data/a.conf  →  {tgt}"));
}

#[test]
fn missing_arguments_fail_with_exit_one() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);

    let (code, out) = run(dir.path(), &["install"]);
    assert_eq!(code, 1);
    assert_eq!(out, "Error: specify a mod or opt to install\navailable: a");

    let (code, out) = run(dir.path(), &["uninstall"]);
    assert_eq!(code, 1);
    assert_eq!(out, "Error: specify a mod or opt to uninstall");

    let (code, out) = run(dir.path(), &["info"]);
    assert_eq!(code, 1);
    assert_eq!(out, "Error: specify a mod or opt to show; available: a");

    let (code, out) = run(dir.path(), &["remove"]);
    assert_eq!(code, 1);
    assert_eq!(out, "Error: specify a mod or opt to remove; available: a");
}

#[test]
fn removed_tag_argument_is_rejected() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");

    let (code, out) = run(
        dir.path(),
        &["map", "-t", "x", "-n", "a", "data/a.conf", &tgt],
    );
    assert_eq!(code, 2);
    assert!(out.contains("unexpected argument '-t'"), "got: {out}");
}

#[test]
fn list_missing_profile_is_empty() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);

    let (code, out) = run(dir.path(), &["list", "-p", "nope"]);
    assert_eq!(code, 0);
    assert_eq!(out, "(empty)");
}

#[test]
fn info_reports_the_opt_enabled_state() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a"), "A\n").unwrap();
    std::fs::write(dir.path().join("data/b"), "B\n").unwrap();
    std::fs::write(
        dir.path().join("ronf.toml"),
        "[mod.kde.opt.base]\nentries = [{ source = \"data/a\", target = \"target/a\" }]\n\
         [mod.kde.opt.konsole]\nentries = [{ source = \"data/b\", target = \"target/b\" }]\n",
    )
    .unwrap();
    run(dir.path(), &["install", "kde.base"]);

    let (code, out) = run(dir.path(), &["info", "kde.konsole"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "kde.konsole (disabled)\n  konsole:\n    ·  data/b  →  target/b"
    );

    let (code, out) = run(dir.path(), &["info", "kde.base"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "kde.base (enabled)\n  base:\n    ✓  data/a  →  target/a"
    );
}

#[test]
fn profile_names_are_validated() {
    let dir = repo();
    init(dir.path());
    let (code, out) = run(dir.path(), &["profile", "add", "", "a"]);
    assert_eq!(code, 1);
    assert!(out.contains("empty profile name"), "got: {out}");

    let (code, out) = run(dir.path(), &["profile", "add", "p", ""]);
    assert_eq!(code, 1);
    assert!(out.contains("empty mod name"), "got: {out}");
}

#[test]
fn profile_add_rejects_an_empty_mod_list() {
    let dir = repo();
    init(dir.path());
    let (code, out) = run(dir.path(), &["profile", "add", "p"]);
    assert_eq!(code, 1);
    assert_eq!(out, "Error: profile must name at least one mod");
}

#[test]
fn applying_an_empty_profile_errors() {
    let dir = repo();
    init(dir.path());
    std::fs::write(dir.path().join("ronf.toml"), "[profile.p]\nmods = []\n").unwrap();
    let (code, out) = run(dir.path(), &["profile", "apply", "p"]);
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "Error: profile 'p' has no mods; add at least one before applying it"
    );
}

#[test]
fn config_rejects_unknown_keys() {
    let dir = repo();
    init(dir.path());
    std::fs::write(dir.path().join("ronf.toml"), "[mod.m]\nbogus = true\n").unwrap();

    let (code, out) = run(dir.path(), &["list"]);
    assert_eq!(code, 1, "unknown keys must be rejected: {out}");
    assert!(
        out.contains("unknown field") && out.contains("bogus"),
        "the parse error must name the key: {out}"
    );
}

#[test]
fn profile_mutations_reject_inline_profile_tables() {
    let dir = repo();
    init(dir.path());
    std::fs::write(
        dir.path().join("ronf.toml"),
        "profile = { p = { mods = [\"a\"] } }\n",
    )
    .unwrap();

    let (code, out) = run(dir.path(), &["profile", "add", "p", "a"]);
    assert_eq!(code, 1);
    assert!(out.contains("must be a table"), "got: {out}");

    let (code, out) = run(dir.path(), &["profile", "remove", "p"]);
    assert_eq!(code, 1);
    assert!(out.contains("must be a table"), "got: {out}");

    let dir = repo();
    init(dir.path());
    std::fs::write(
        dir.path().join("ronf.toml"),
        "[profile]\np = { mods = [\"a\"] }\n",
    )
    .unwrap();
    let (code, out) = run(dir.path(), &["profile", "add", "p", "a"]);
    assert_eq!(code, 1);
    assert!(out.contains("must be a table"), "got: {out}");
}

#[test]
fn add_rejects_a_mod_level_entry_when_the_mod_has_opts() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/c"), "SYS\n").unwrap();
    std::fs::write(
        dir.path().join("ronf.toml"),
        "[mod.kde.opt.base]\nentries = []\n",
    )
    .unwrap();
    let tgt = target(dir.path(), "target/c");

    let (code, out) = run(dir.path(), &["add", "-n", "kde", "data/c", &tgt]);
    assert_eq!(code, 1);
    assert!(out.contains("cannot add a mod-level entry"), "got: {out}");
    assert!(
        dir.path().join("target/c").exists(),
        "target must stay in place"
    );
}

#[test]
fn add_reports_the_config_mode() {
    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("target/d"), "SYS\n").unwrap();
    std::fs::write(
        dir.path().join("ronf.toml"),
        "[mod.app.opt.main]\nmode = \"copy\"\nentries = []\n",
    )
    .unwrap();
    let tgt = target(dir.path(), "target/d");

    let (code, out) = run(dir.path(), &["add", "-n", "app.main", "data/d", &tgt]);
    assert_eq!(code, 0);
    assert!(out.contains("copy done"), "got: {out}");
    assert!(!dir.path().join("target/d").is_symlink());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("target/d")).unwrap(),
        "SYS\n"
    );
}

#[test]
fn uninstall_failures_are_reported_and_exit_one() {
    use std::os::unix::fs::PermissionsExt;

    let dir = repo();
    init(dir.path());
    std::fs::create_dir_all(dir.path().join("data")).unwrap();
    std::fs::create_dir(dir.path().join("target")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);
    let (code, _) = run(dir.path(), &["install", "a"]);
    assert_eq!(code, 0);

    let parent = dir.path().join("target");
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = parent.join(".probe");
    if std::fs::write(&probe, "").is_ok() {
        std::fs::remove_file(&probe).unwrap();
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }

    let (code, out) = run(dir.path(), &["uninstall", "a"]);
    std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(code, 1, "failed uninstall must exit 1: {out}");
    assert!(
        out.contains("uninstalled 0 of 1 entries for a"),
        "got: {out}"
    );
    assert!(
        dir.path().join("target/a.conf").is_symlink(),
        "failed removal must leave the target in place"
    );
}

#[test]
fn sync_plan_does_not_require_the_repo_lock() {
    use std::fs::OpenOptions;

    let dir = repo();
    init(dir.path());
    std::fs::create_dir(dir.path().join("data")).unwrap();
    std::fs::write(dir.path().join("data/a.conf"), "A\n").unwrap();
    let tgt = target(dir.path(), "target/a.conf");
    run(dir.path(), &["map", "-n", "a", "data/a.conf", &tgt]);

    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.path().join(".ronf/lock"))
        .unwrap();
    fs2::FileExt::lock_exclusive(&lock).unwrap();
    let (code, out) = run(dir.path(), &["sync", "--plan"]);
    assert_eq!(code, 0, "{out}");
    fs2::FileExt::unlock(&lock).unwrap();
}
