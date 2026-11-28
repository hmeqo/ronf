# sync-pipeline — the sync pipeline

## Overview

`apply_intent` is the single path from intent to filesystem operations. It is a linear, ownership-phased transaction in `crates/ronf-core/src/service/apply/`:

`ApplySession::begin(..).plan(&dyn FsRead)` → `ApplyPlanned::execute(&dyn FsRead, &dyn FsWrite, &dyn BackupStore)` → `ApplyExecuted::commit()`.

Each phase consumes `self`, so plan-before-execute and execute-before-commit are compile-time enforced. Decisions (which actions enter the plan) stay pure; IO stays behind the ports.

## Design

### Four-source merge (`Reconciler::drift`)

```mermaid
flowchart TD
    subgraph inputs
        C[Config declarations]
        I[Intent expectation]
        S[State facts]
        F[FsRead observations]
    end
    C --> L1
    I --> L1
    S --> L1
    F -. source/target observations .-> L1
    L1["Loop 1: per id in intent"] -->|PlanAction| P[SyncPlan]
    S --> L2
    L2["Loop 2: per state node outside intent"] -->|Remove| P
```

- **Loop 1** walks `intent.iter()` (sorted `BTreeSet`). A node config does not declare is skipped (Loop 2 cleans up). For each entry:
  1. target parent occupied by a file → `Skip(Failed(...))`.
  2. Symlink mode: `source_exists` only (no content fingerprint). Copy mode: `source_fingerprint`; `Ok(None)` → `Skip(MissingSource)`.
  3. observe target via `FsRead::target_state` → `Missing | File | Dir | Symlink { points_to_source }`.
  4. `decide(mode, recorded, target)` is a pure table (`crates/ronf-core/src/decide.rs`):
     - Symlink: missing/foreign/dangling link → `Link`; link to the source → `UpToDate`; real file/dir with no record → `Link` (first backup); real file/dir with a record → `Skip(Failed("target is a file|directory in a symlink slot; remove it first"))`.
     - Copy: matching hash + real file/dir → `UpToDate`; otherwise `Copy`.
  5. `PlanAction` carries the step, `EntryRef`, and one `Annotation`: `Update` (record exists), `Backup` (Link/Copy over a real file/dir with no record), or `None`.
- **Loop 1 Unlink**: state targets of an enabled node whose config entries were removed or renamed → `Unlink`; sorted by target.
- **Loop 2**: state nodes not covered by the intent (or absent from config) → one `Remove` per entry, annotated `Restore` when a BackupRecord exists. Coverage uses `Intent::includes`, so a coarse Mod record stays when any of its opts is enabled.
- **Finishing**: `selections` (node-level Enable/Disable delta) and docs snapshots. There are no parallel `updates/backups/restores` vectors: annotations live on the action.

### Execute and record (`SyncExecutor`)

- `Link`/`Copy`: if the target is a symlink, remove it; if the annotation is `Backup`, move the existing file/dir into `.ronf/backup/<id>/`; then create the link or copy the tree. If the final operation fails after a backup, the executor restores it and drops the record; a failed restore is appended to the error (`link: ...; restore failed: ...`).
- `Unlink`: remove the target, prune empty parents, drop its BackupRecord (the file stays as an orphan).
- `Remove`: restore the recorded backup when `Annotation::Restore` (missing backup → delete); otherwise delete; prune parents and empty backup dirs.
- `Skip(UpToDate)` → `AlreadySynced`; `MissingSource` → `Skipped("source missing")`; `Failed(s)` → `Failed(s)`.
- After Link/Copy, and for `AlreadySynced` with no record, `record_sync_state` re-reads the source fingerprint and writes `entries[target]`; a vanished source re-judges the result `Failed`. Unlinked/Restored/Removed delete the record; empty node records are pruned.

### Commit and projections (`ApplyExecuted::commit`)

- docs cache: live set = mods that declare docs and are covered by intent; content is stored, never a hash.
- `project_enabled` copies `intent.as_set()` into `state.enabled` and reports whether it changed.
- Saves only when the whole snapshot differs from the pre-plan clone; `StateStore::save` is atomic.
- Notes come from `docs.notes` of intent-covered mods only.

### Docs preview

`Reconciler` emits `DocsSnapshot { mod_name, current, cached }`; `crates/ronf-core/src/service/docs.rs` turns them into line diffs with `similar` for both the preview (`PlanView.docs`) and the report. The pure core types have no text-diff dependency; `crates/ronf-core/src/service/docs.rs` owns `similar`.

## Boundaries

- Only nodes inside the intent are added; nodes config declares but intent does not cover are removed by Loop 2.
- Per-entry errors never abort the whole sync; they appear as `Skip(Failed)` or `Outcome::Failed` and set the command exit code.
- A missing source is `Skipped`, not `Failed` (exit code stays 0).
- Single-user CLI: mutating runs hold `.ronf/lock`, so a second instance fails fast; there is no cross-machine coordination.

## Trade-offs

- **Metadata directory fingerprint**: directories are identified by sorted path/type/size/mtime/link dest, not contents. Cheap enough for large trees (wallpapers, plugin dirs) but blind to same-size/same-mtime edits.
- **Annotations at planning time**: execution never recomputes first-backup decisions; the plan is the single source for the backup/restore/update markers.
- **Symlink mode ignores content changes**: the link always sees live content, so drift does not relink on a content edit (it does relink dangling/mis-pointed/missing links).
- **Status uses light FS checks** (`target_state`/`source_exists`/`target_parent_blocked`); no hashing.

## Pitfalls

- **`covers` and `includes` are not symmetric**: mutators (`Intent::with/without`) use `covers`; Reconciler, views and docs use `includes`. Mixing them hides opt-bearing mods.
- **A recorded real file/dir in a symlink slot is a visible skip**, not a rebuild; remove the path manually to let the next sync link it.
- **`remove` is not atomic across files/config/state**: a failure after the apply leaves the filesystem converged; rerun the command.
- **Directory mirror deletes target entries missing from the source**; first-sync backup is the only automatic safety net for pre-existing content.
