use std::path::PathBuf;

use anyhow::Result;
use ronf_core::{
    RonfSvc,
    config::Entry,
    ids::{ModName, NodeId, OptName},
    intent::Intent,
    mode::SyncMode,
    paths::{RepoPath, SystemPath},
    plan::Annotation,
    report::Outcome,
    status::EntryStatus,
};
use tempfile::TempDir;

fn first_entry_status(r: &RonfSvc, id: &NodeId) -> EntryStatus {
    r.mod_detail(id, &r.current_intent())
        .unwrap()
        .groups
        .iter()
        .flat_map(|g| g.entries.iter())
        .next()
        .unwrap()
        .status
}

fn repo() -> Result<(TempDir, RonfSvc)> {
    let dir = TempDir::new()?;
    std::fs::write(dir.path().join("ronf.toml"), "")?;
    std::fs::create_dir_all(dir.path().join(".ronf"))?;
    let ronf = ronf::cli::assembly::load(dir.path().to_path_buf())?;
    Ok((dir, ronf))
}

fn write_source(dir: &TempDir, rel: &str, content: &str) -> PathBuf {
    let path = dir.path().join(rel);
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

fn map(r: &mut RonfSvc, name: &str, source: &str, target: &str, mode: SyncMode) -> Result<()> {
    let (m, p) = name
        .split_once('.')
        .map(|(m, p)| (ModName::from(m), Some(OptName::from(p))))
        .unwrap_or((ModName::from(name), None));
    let entry = Entry {
        source: RepoPath(PathBuf::from(source)),
        target: SystemPath(PathBuf::from(shellexpand::full(target)?.into_owned())),
        mode: Some(mode),
    };
    r.add_entry(&m, p.as_ref(), &entry)
}

fn reload(r: &mut RonfSvc, dir: &TempDir) -> Result<()> {
    *r = ronf::cli::assembly::load(dir.path().to_path_buf())?;
    Ok(())
}

/// 测试 target 落在 TempDir 内（自动清理，进程/测试间不共享）。
fn tmp_target(dir: &TempDir, name: &str) -> String {
    dir.path()
        .join(format!("t-{name}"))
        .to_string_lossy()
        .into_owned()
}

#[test]
fn test_init_required() -> Result<()> {
    let dir = TempDir::new()?;
    let err = ronf::cli::assembly::load(dir.path().to_path_buf())
        .err()
        .expect("missing config must error");
    let msg = format!("{err:#}");
    assert!(
        msg.contains("ronf init"),
        "expected 'ronf init' hint, got: {msg}"
    );
    Ok(())
}

#[test]
fn test_init_then_load() -> Result<()> {
    let dir = TempDir::new()?;
    std::fs::write(dir.path().join("ronf.toml"), "")?;
    std::fs::create_dir_all(dir.path().join(".ronf"))?;
    let ronf = ronf::cli::assembly::load(dir.path().to_path_buf())?;
    assert_eq!(ronf.mods().count(), 0);
    Ok(())
}

#[test]
fn test_symlink_sync() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/kitty.conf", "font_size=14");
    let tgt = tmp_target(&dir, "kitty");
    map(&mut r, "kitty", "data/kitty.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    assert_eq!(r.mods().count(), 1);
    // 未启用 ≠ 待同步：map 只声明，不 enable 就不进同步计划（Pending 仅指已选择未同步）
    assert_eq!(
        first_entry_status(&r, &NodeId::Mod(ModName::from("kitty"))),
        EntryStatus::Disabled
    );

    r.enable_node(&NodeId::Mod(ModName::from("kitty")))?;
    reload(&mut r, &dir)?;
    assert_eq!(
        first_entry_status(&r, &NodeId::Mod(ModName::from("kitty"))),
        EntryStatus::Synced
    );
    assert!(std::path::Path::new(&tgt).is_symlink());
    Ok(())
}

#[test]
fn test_sync_records_an_already_linked_target() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/a", "A\n");
    std::fs::create_dir(dir.path().join("target"))?;
    let target = dir.path().join("target/a");
    std::os::unix::fs::symlink(dir.path().join("data/a"), &target)?;
    std::fs::write(
        dir.path().join("ronf.toml"),
        format!(
            "[mod.app]\nentries = [{{ source = \"data/a\", target = \"{}\" }}]\n",
            target.display()
        ),
    )?;
    std::fs::write(
        dir.path().join(".ronf/state.toml"),
        "schema_version = 1\nenabled = [\"app\"]\n",
    )?;
    reload(&mut r, &dir)?;

    let intent = r.current_intent();
    r.apply_intent(&intent)?;

    let id = NodeId::Mod(ModName::from("app"));
    assert!(
        r.state()
            .entry_hash(&id, &SystemPath(target.clone()))
            .is_some()
    );
    assert_eq!(first_entry_status(&r, &id), EntryStatus::Synced);
    Ok(())
}

#[test]
fn test_copy_sync() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/test.conf", "key=value");
    map(
        &mut r,
        "app",
        "data/test.conf",
        &tmp_target(&dir, "app-copy"),
        SyncMode::Copy,
    )?;
    reload(&mut r, &dir)?;

    let results = r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(results.iter().any(|r| matches!(r.outcome, Outcome::Copied)));
    let copy_target = tmp_target(&dir, "app-copy");
    let target = std::path::Path::new(&copy_target);
    assert!(!target.is_symlink());
    assert_eq!(std::fs::read_to_string(target)?, "key=value");
    Ok(())
}

#[test]
fn test_part_path() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/kde/kdeglobals", "kdeglobals");
    write_source(&dir, "data/kde/kwinrc", "kwinrc");

    let entry = Entry {
        source: RepoPath(PathBuf::from("data/kde/kdeglobals")),
        target: SystemPath(PathBuf::from(tmp_target(&dir, "kdeglobals"))),
        mode: Some(SyncMode::Symlink),
    };
    r.add_entry(&ModName::from("kde"), Some(&OptName::from("base")), &entry)?;
    let entry = Entry {
        source: RepoPath(PathBuf::from("data/kde/kwinrc")),
        target: SystemPath(PathBuf::from(tmp_target(&dir, "kwinrc"))),
        mode: Some(SyncMode::Symlink),
    };
    r.add_entry(&ModName::from("kde"), Some(&OptName::from("base")), &entry)?;

    reload(&mut r, &dir)?;
    assert_eq!(r.mods().count(), 1);
    let mods: Vec<_> = r.mods().collect();
    assert_eq!(mods[0].opts.len(), 1);
    assert_eq!(
        mods[0].opts.values().next().unwrap().name,
        OptName::from("base")
    );
    assert_eq!(mods[0].opts.values().next().unwrap().entries.len(), 2);
    Ok(())
}

#[test]
fn test_relink_broken_symlink() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-relink");
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    let target = std::path::Path::new(&tgt);
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(target.is_symlink());

    std::fs::remove_file(target)?;
    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .any(|a| matches!(a.step, ronf_core::plan::Step::Link)),
        "expected Link action for broken symlink"
    );

    let report = r.apply_intent(&intent)?;
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Linked)),
        "broken symlink must be relinked: {report:#?}"
    );
    Ok(())
}

/// 悬空 symlink（dest 不可解析）且 recorded hash == source hash：drift 必须产出 Link。
#[test]
fn test_relink_dangling_symlink() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-dangle");
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    let target = std::path::Path::new(&tgt);
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(target.is_symlink());

    std::fs::remove_file(target)?;
    std::os::unix::fs::symlink("/nonexistent/renamed-source", target)?;

    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .any(|a| matches!(a.step, ronf_core::plan::Step::Link)),
        "hash 未变的悬空链接也必须重建: {plan:#?}"
    );

    let report = r.apply_intent(&intent)?;
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Linked)),
        "dangling symlink must be relinked: {report:#?}"
    );
    assert!(target.canonicalize().is_ok(), "重建后链接必须可解析");
    Ok(())
}

/// 空壳 prune：disable 后 entries 清空的节点记录必须消失（内存 + 磁盘），不留空壳。
#[test]
fn test_disable_prunes_empty_node_record() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-prune");
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert_eq!(r.state().nodes.len(), 1, "enable 后应有一条节点记录");

    r.disable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(
        r.state().nodes.is_empty(),
        "disable 后空壳节点必须被 prune: {:#?}",
        r.state().nodes
    );

    reload(&mut r, &dir)?;
    assert!(
        r.state().nodes.is_empty(),
        "state.toml 重载后不得再有空壳记录"
    );
    Ok(())
}

/// 空壳节点在下次 apply（含无动作 sync）即被 prune 并落盘清除——load 不做写时副作用，
/// 收敛发生在唯一写路径。
#[test]
fn test_apply_prunes_empty_shells() -> Result<()> {
    let dir = TempDir::new()?;
    std::fs::write(dir.path().join("ronf.toml"), "")?;
    std::fs::create_dir_all(dir.path().join(".ronf"))?;
    let state_path = dir.path().join(".ronf/state.toml");
    let gone = tmp_target(&dir, "ghost");
    std::fs::write(&gone, "old content")?;
    std::fs::write(
        &state_path,
        format!(
            r#"schema_version = 1
enabled = []
[[nodes]]
id = "kde.konsole"
[nodes.entries]

[[nodes]]
id = "ghost"
[nodes.entries."{gone}"]
hash = "h"
"#
        ),
    )?;
    let mut r = ronf::cli::assembly::load(dir.path().to_path_buf())?;
    assert_eq!(r.state().nodes.len(), 2);

    r.apply_intent(&Intent::default())?;
    assert!(
        r.state().nodes.is_empty(),
        "空壳与 config 已删记录均应在 apply 后消失: {:#?}",
        r.state().nodes
    );
    assert!(
        !std::path::Path::new(&gone).exists(),
        "state 残留目标的删除必须落在 TempDir 内"
    );
    let text = std::fs::read_to_string(&state_path)?;
    assert!(!text.contains("kde.konsole"), "落盘后不得残留空壳:\n{text}");
    assert!(
        !text.contains("ghost"),
        "落盘后不得残留已删节点记录:\n{text}"
    );
    Ok(())
}

#[test]
fn test_backup_first_sync_then_restore() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "repo content");
    let tgt = tmp_target(&dir, "app-bak");
    std::fs::write(&tgt, "pre-existing user file")?;
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    let backup_file = dir.path().join(".ronf/backup/app/t-app-bak");
    assert!(
        backup_file.exists(),
        "expected backup of pre-existing target"
    );
    assert!(
        r.state()
            .backups
            .iter()
            .any(|b| b.id == NodeId::Mod(ModName::from("app")))
    );

    r.disable_node(&NodeId::Mod(ModName::from("app")))?;
    assert_eq!(std::fs::read_to_string(&tgt)?, "pre-existing user file");
    assert!(
        !backup_file.exists(),
        "backup should be consumed by restore"
    );
    assert!(r.state().backups.is_empty());
    assert!(
        !dir.path().join(".ronf/backup/app").exists(),
        "empty backup dir should be pruned"
    );
    assert!(
        !dir.path().join(".ronf/backup").exists(),
        "empty backup root should be pruned"
    );
    Ok(())
}

#[test]
fn test_backup_skipped_after_first_sync() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "v1");
    let tgt = tmp_target(&dir, "app-rebak");
    std::fs::write(&tgt, "user file")?;
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    let backup_dir = dir.path().join(".ronf/backup/app");
    let backups_after_first = std::fs::read_dir(&backup_dir).unwrap().count();

    write_source(&dir, "data/app.conf", "v2");
    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let report = r.apply_intent(&intent)?;
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::AlreadySynced)),
        "symlink mode keeps the live link on content change: {report:#?}"
    );

    let backups_after_second = std::fs::read_dir(&backup_dir).unwrap().count();
    assert_eq!(
        backups_after_first, backups_after_second,
        "already-synced target must not be backed up again"
    );
    Ok(())
}

#[test]
fn test_backup_stale_aborts_entry() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "repo content");
    let tgt = tmp_target(&dir, "app-stale");
    std::fs::write(&tgt, "user file")?;
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    // 伪造旧备份残留（正常流不可达的错误态）
    let backup_dir = dir.path().join(".ronf/backup/app");
    std::fs::create_dir_all(&backup_dir)?;
    std::fs::write(backup_dir.join("t-app-stale"), "stale backup")?;

    let results = r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(
        results
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Failed(_))),
        "stale backup must abort the entry"
    );
    assert_eq!(
        std::fs::read_to_string(&tgt)?,
        "user file",
        "target must not be deleted on abort"
    );
    Ok(())
}

#[test]
fn test_second_sync_is_idempotent() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    map(
        &mut r,
        "app",
        "data/app.conf",
        &tmp_target(&dir, "app-idem"),
        SyncMode::Symlink,
    )?;
    reload(&mut r, &dir)?;

    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let first = r.apply_intent(&intent)?;
    assert!(
        first
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Linked))
    );

    let second = r.apply_intent(&intent)?;
    assert!(
        second
            .actions
            .iter()
            .all(|a| matches!(a.outcome, Outcome::AlreadySynced)),
        "second sync must be all up-to-date"
    );
    Ok(())
}

#[test]
fn test_unknown_mod_enable_errors() -> Result<()> {
    let (_dir, mut r) = repo()?;
    let err = r
        .enable_node(&NodeId::Mod(ModName::from("nonexistent")))
        .unwrap_err();
    let msg = format!("{err:#}");
    assert!(
        msg.contains("node not found"),
        "expected node not found, got: {msg}"
    );
    Ok(())
}

#[test]
fn test_status_source_missing() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    map(
        &mut r,
        "app",
        "data/app.conf",
        &tmp_target(&dir, "app-missing"),
        SyncMode::Symlink,
    )?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;

    std::fs::remove_file(dir.path().join("data/app.conf"))?;
    assert_eq!(
        first_entry_status(&r, &NodeId::Mod(ModName::from("app"))),
        EntryStatus::SourceMissing
    );
    Ok(())
}

#[test]
fn test_status_dangling_link_is_pending() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-broken");
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;

    let target = std::path::Path::new(&tgt);
    std::fs::remove_file(target)?;
    std::os::unix::fs::symlink("/nonexistent-target", target)?;
    assert_eq!(
        first_entry_status(&r, &NodeId::Mod(ModName::from("app"))),
        EntryStatus::Pending
    );
    Ok(())
}

/// Broken 只留给 sync 无法干净修复的状态：真文件占着 symlink 模式的 target 位
/// （create_symlink 必失败）→ Broken；缺失/悬空/异指等可重建态归 Pending。
#[test]
fn test_status_file_vs_symlink_mode_is_broken() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-file-broken");
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(std::path::Path::new(&tgt).is_symlink());

    // 用户用真文件覆盖 symlink 位 → link 模式无法覆盖（备份位已同步过不备份），sync 修不了。
    std::fs::remove_file(&tgt)?;
    std::fs::write(&tgt, "user file over symlink slot")?;
    assert_eq!(
        first_entry_status(&r, &NodeId::Mod(ModName::from("app"))),
        EntryStatus::Broken
    );
    Ok(())
}

/// target 搬家且内容 hash 一致 → 标准两行：Link（新 target）+ Unlink（旧 target），旧路径删除可见。
#[test]
fn test_target_move_yields_unlink_and_link() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let old_tgt = tmp_target(&dir, "app-move-old");
    map(&mut r, "app", "data/app.conf", &old_tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    assert!(std::path::Path::new(&old_tgt).is_symlink());

    let new_tgt = tmp_target(&dir, "app-move-new");
    let cfg = std::fs::read_to_string(dir.path().join("ronf.toml"))?;
    std::fs::write(
        dir.path().join("ronf.toml"),
        cfg.replace(&old_tgt, &new_tgt),
    )?;
    reload(&mut r, &dir)?;

    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let plan = r.drift_plan(&intent)?;
    let links: Vec<_> = plan
        .actions
        .iter()
        .filter_map(|a| match a.step {
            ronf_core::plan::Step::Link => Some(&a.entry),
            _ => None,
        })
        .collect();
    assert_eq!(links.len(), 1, "搬家应有一条 Link: {plan:#?}");
    let unlinks: Vec<_> = plan
        .actions
        .iter()
        .filter_map(|a| match a.step {
            ronf_core::plan::Step::Unlink => Some(&a.entry),
            _ => None,
        })
        .collect();
    assert_eq!(unlinks.len(), 1, "搬家应有一条 Unlink: {plan:#?}");
    assert_eq!(
        unlinks[0].target.to_string_lossy(),
        old_tgt,
        "Unlink 指向旧 target: {plan:#?}"
    );
    assert!(
        plan.actions
            .iter()
            .all(|a| a.annotation != Annotation::Update),
        "搬家新 target 无记录 = 新增非修改: {:#?}",
        plan.actions
    );

    let report = r.apply_intent(&intent)?;
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Linked)),
        "moved target must be linked: {report:#?}"
    );
    assert!(
        report
            .actions
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Unlinked))
    );
    assert!(
        !std::path::Path::new(&old_tgt).exists(),
        "旧 target 必须被移除"
    );
    assert!(
        std::path::Path::new(&new_tgt).is_symlink(),
        "新 target 必须为 symlink"
    );
    let rec = r
        .state()
        .nodes
        .get(&NodeId::Mod(ModName::from("app")))
        .expect("state 应有 app 记录");
    assert!(
        rec.entries
            .contains_key(&SystemPath(PathBuf::from(&new_tgt))),
        "state 应记录新 target"
    );
    assert!(
        !rec.entries
            .contains_key(&SystemPath(PathBuf::from(&old_tgt))),
        "state 不得残留旧 target"
    );
    let second = r.apply_intent(&intent)?;
    assert!(
        second
            .actions
            .iter()
            .all(|a| matches!(a.outcome, Outcome::AlreadySynced)),
        "搬完后 sync 幂等: {second:#?}"
    );
    Ok(())
}

/// target 搬家同时内容也变 → 两条如实显示（删旧 + 加新，不做合并）。
#[test]
fn test_target_move_with_content_change_two_actions() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "v1");
    let old_tgt = tmp_target(&dir, "app-cmove-old");
    map(&mut r, "app", "data/app.conf", &old_tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;

    write_source(&dir, "data/app.conf", "v2-changed");
    let new_tgt = tmp_target(&dir, "app-cmove-new");
    let cfg = std::fs::read_to_string(dir.path().join("ronf.toml"))?;
    std::fs::write(
        dir.path().join("ronf.toml"),
        cfg.replace(&old_tgt, &new_tgt),
    )?;
    reload(&mut r, &dir)?;

    let intent = Intent::from_ids([NodeId::Mod(ModName::from("app"))]);
    let plan = r.drift_plan(&intent)?;
    let has_link = plan
        .actions
        .iter()
        .any(|a| matches!(a.step, ronf_core::plan::Step::Link));
    let has_unlink = plan
        .actions
        .iter()
        .any(|a| matches!(a.step, ronf_core::plan::Step::Unlink));
    assert!(
        has_link && has_unlink,
        "内容也变时保留 Link+Unlink 两条: {plan:#?}"
    );
    Ok(())
}

/// 首次安装时 target 曾备份（用户文件进 .ronf/backup）→ target 搬家后旧 target 的
/// BackupRecord 必须清除（不还原到已废弃路径）；备份文件保留为孤儿供用户手动清理。
#[test]
fn test_move_drops_backup_record_keeps_file() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let old_tgt = tmp_target(&dir, "app-bbak-old");
    let new_tgt = tmp_target(&dir, "app-bbak-new");
    std::fs::write(&old_tgt, "user file at old location")?;
    map(&mut r, "app", "data/app.conf", &old_tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    r.enable_node(&NodeId::Mod(ModName::from("app")))?;
    let app = NodeId::Mod(ModName::from("app"));
    let backup_file = dir.path().join(".ronf/backup/app/t-app-bbak-old");
    assert!(backup_file.exists(), "首次安装应备份用户文件");
    assert!(
        r.state()
            .backups
            .iter()
            .any(|b| b.id == app && b.target_path == SystemPath(PathBuf::from(&old_tgt)))
    );

    let cfg = std::fs::read_to_string(dir.path().join("ronf.toml"))?;
    std::fs::write(
        dir.path().join("ronf.toml"),
        cfg.replace(&old_tgt, &new_tgt),
    )?;
    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([app.clone()]);
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .all(|a| a.annotation != Annotation::Backup),
        "A→B 是 ronf 自身 link，不产生新备份: {plan:#?}"
    );
    r.apply_intent(&intent)?;
    assert!(
        !r.state()
            .backups
            .iter()
            .any(|b| b.id == app && b.target_path == SystemPath(PathBuf::from(&old_tgt))),
        "旧 target 的 BackupRecord 必须清除"
    );
    assert!(backup_file.exists(), "备份文件保留为孤儿（宁留勿删）");

    r.disable_node(&app)?;
    assert!(backup_file.exists(), "孤儿备份文件不得被自动删除");
    Ok(())
}

/// 用户手动清理 .ronf/backup 里的备份文件后，uninstall 不得报错（文件缺失 = 无备份，
/// 走 Remove 语义）；残留的 BackupRecord 同步收敛。
#[test]
fn test_removed_backup_file_not_an_error() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app.conf", "content");
    let tgt = tmp_target(&dir, "app-cleaned");
    std::fs::write(&tgt, "pre-existing user file")?;
    map(&mut r, "app", "data/app.conf", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;
    let app = NodeId::Mod(ModName::from("app"));
    r.enable_node(&app)?;

    let backup_file = dir.path().join(".ronf/backup/app/t-app-cleaned");
    assert!(backup_file.exists());
    // 备份文件失效，record 仍在内存/state 中
    std::fs::remove_file(&backup_file)?;

    let results = r.disable_node(&app)?;
    assert!(
        results
            .iter()
            .all(|a| !matches!(a.outcome, Outcome::Failed(_))),
        "清理备份后 uninstall 不得报错: {results:#?}"
    );
    assert!(
        results
            .iter()
            .any(|a| matches!(a.outcome, Outcome::Removed)),
        "走 Remove 语义删除 symlink: {results:#?}"
    );
    assert!(!std::path::Path::new(&tgt).exists());
    assert!(
        r.state().backups.iter().all(|b| !(b.id == app)),
        "失效的 BackupRecord 应同步收敛"
    );
    Ok(())
}

/// 目录 source：symlink 模式链接整个目录；目录内容变化不需要重建链接。
#[test]
fn test_symlink_dir_source() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/nvim/init.lua", "print('hi')");
    write_source(&dir, "data/nvim/lua/plugins.lua", "return {}");
    let tgt = tmp_target(&dir, "nvim");
    map(&mut r, "nvim", "data/nvim", &tgt, SyncMode::Symlink)?;
    reload(&mut r, &dir)?;

    let nvim = NodeId::Mod(ModName::from("nvim"));
    let results = r.enable_node(&nvim)?;
    assert!(
        results.iter().any(|x| matches!(x.outcome, Outcome::Linked)),
        "directory source must link: {results:#?}"
    );
    let target = std::path::Path::new(&tgt);
    assert!(target.is_symlink());
    assert!(target.join("init.lua").is_file());
    assert!(target.join("lua/plugins.lua").is_file());

    // 内容未变 → 无动作
    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([nvim.clone()]);
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .all(|a| matches!(a.step, ronf_core::plan::Step::Skip(_))),
        "unchanged directory must be up to date: {plan:#?}"
    );

    // 目录内容变化对 symlink 模式无需重建：链接始终指向源目录
    std::thread::sleep(std::time::Duration::from_millis(10));
    write_source(&dir, "data/nvim/lua/extra.lua", "return 1");
    reload(&mut r, &dir)?;
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .all(|a| matches!(a.step, ronf_core::plan::Step::Skip(_))),
        "symlinked directory stays up to date on content change: {plan:#?}"
    );
    Ok(())
}

/// 目录 source：copy 模式复制整棵目录，第二次 sync 判定为已同步。
#[test]
fn test_copy_dir_source() -> Result<()> {
    let (dir, mut r) = repo()?;
    write_source(&dir, "data/app/a.conf", "a");
    write_source(&dir, "data/app/sub/b.conf", "b");
    let tgt = tmp_target(&dir, "app-dir");
    map(&mut r, "app", "data/app", &tgt, SyncMode::Copy)?;
    reload(&mut r, &dir)?;

    let app = NodeId::Mod(ModName::from("app"));
    let results = r.enable_node(&app)?;
    assert!(
        results.iter().any(|x| matches!(x.outcome, Outcome::Copied)),
        "directory source must copy: {results:#?}"
    );
    let target = std::path::Path::new(&tgt);
    assert!(!target.is_symlink());
    assert_eq!(std::fs::read_to_string(target.join("sub/b.conf"))?, "b");

    reload(&mut r, &dir)?;
    let intent = Intent::from_ids([app]);
    let plan = r.drift_plan(&intent)?;
    assert!(
        plan.actions
            .iter()
            .all(|a| matches!(a.step, ronf_core::plan::Step::Skip(_))),
        "copied directory must be up to date: {plan:#?}"
    );
    Ok(())
}
