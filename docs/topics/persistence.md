# persistence — on-disk formats and semantics

## Overview

Three kinds of on-disk data: `ronf.toml` (user declarations, hand-editable), `.ronf/state.toml` (machine-written fact snapshot, schema v1), `.ronf/backup/<id>/` (backed-up files or directories). Schema fields come from the serde structs in `crates/ronf/src/infra/config/raw.rs` and `crates/ronf/src/infra/state/raw.rs`; `repo.rs` and `store.rs` are the toml adapters around them.

## Design

### ronf.toml semantics

- **Mode resolution**: parsing reads `mode`; the domain chain is entry.mode → opt.mode → mod.mode → default Symlink (`Config::mode_for`). An unknown mode string errors.
- **Target expressions**: `shellexpand::full` (`~`, `$VAR`, `${VAR}`); a failed expansion errors.
- **Location**: the config must be in cwd, no upward search; a missing file errors with the `ronf init` hint.
- **Ordering**: mods/opts/profiles parse into `BTreeMap` (name order); entries keep file order.
- **Strict keys**: `Raw*` structs use `deny_unknown_fields`, so a typo or a removed key errors instead of being ignored.
- **Writes**: every mutation rewrites in place with `toml_edit` through a temp file + rename (`write_atomic`), preserving comments/formatting in standard-table layout. Inline `mod`/`opt` tables are rewritten; an inline `profile` table is rejected by profile mutations instead of being replaced. `init` creates an empty file; `add` renames the system path into the repo.

### state.toml (schema v1)

```toml
schema_version = 1
enabled = ["fish", "kde.base"]

[[nodes]]
id = "fish"

[nodes.entries."/home/u/.config/fish/config.fish"]
hash = "..."

[[docs_cache]]
mod_name = "fish"
content = "note: restart fish"

[[backups]]
id = "fish"
target_path = "/home/u/.config/fish/config.fish"
backup_path = "/repo/.ronf/backup/fish/config.fish"
```

- Missing file → empty snapshot. `schema_version` is required and must be `1`; a missing or other value errors (newer ones as `StateVersion`).
- `enabled` is a `BTreeSet<NodeId>` serialized sorted. `nodes` is a `BTreeMap<NodeId, NodeRecord>`; each record's `entries` is a `BTreeMap<SystemPath, hash>`, serialized sorted.
- `docs_cache` stores `mod_name + content`.
- `backups` is serialized sorted by `(id, target_path)`.
- Saves are atomic: temp file in `.ronf/`, `sync_all`, rename, parent-directory sync (`crates/ronf/src/infra/atomic.rs`).

### backup layout

- `.ronf/backup/<id>/<filename>`: `<id>` is the NodeId string (`kitty` or `kde.base`); `<filename>` is the target's file name. A directory target is renamed whole; restore removes whatever now occupies the target (file, symlink or directory) before renaming back.
- **Same-name collision**: two same-named targets in different directories under one id share a slot; the second entry aborts with `BackupSlotOccupied`.
- **Orphans**: `Unlink` clears the BackupRecord but keeps the backup file. A hand-deleted backup file makes `Remove` fall back to deletion without error.
- Empty backup directories are pruned after `Remove`.

## Boundaries

- `state.toml` is machine-written: never edit by hand; schema changes go through the Raw layer and the version check.
- Backup files are user data: the program only renames them and removes empty directories.

## Pitfalls

- A state file without `schema_version` is rejected; bump `SCHEMA_VERSION` when the shape changes.
- `nodes` is keyed by NodeId and `entries` by `SystemPath`, so hand-written target strings must match the typed path exactly.
- Unknown keys are ignored in `state.toml` (machine-written), but rejected in `ronf.toml`.
- A BackupRecord is written only after a successful rename; the executor keeps that order and rolls back on failure where it can.
