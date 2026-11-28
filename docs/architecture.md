# architecture — overview

## Architecture declaration

Three-crate Rust workspace. `ronf-core` holds the pure types, decision tables, ports, the `RonfSvc` use-case layer, the phased apply transaction, and the CLI/TUI-agnostic view projections; it has no IO dependency. `ronf` (cli + bin) is the composition root: it implements the ports under `src/infra` with toml/blake3/symlink/flock and composes core. `ronf-testkit` implements the ports in memory for core tests. Dependencies point one way: `ronf → ronf-core`; core cannot name an adapter or CLI type, and no core module can name toml/io/ratatui.

## Key data flows

### Four-source merge and commit pipeline

```mermaid
flowchart LR
    Config[Config declarations] --> R{Reconciler.drift}
    Intent[Intent expectation] --> R
    State[State facts] --> R
    FS[FsRead observations] -. target_state / fingerprint .-> R
    R --> Plan["SyncPlan (PlanAction + selection + docs snapshots)"]
    Plan --> Session[ApplySession.plan]
    Session --> Ex[ApplyPlanned.execute]
    Ex --> Rec[state.nodes records + state.backups]
    Ex --> Cm[ApplyExecuted.commit]
    Cm --> PE[project_enabled]
    PE --> En[state.enabled projection]
    Cm --> DC[save_docs_cache]
    DC --> Docs[state.docs_cache]
    Rec --> Save{"state snapshot changed?"}
    En --> Save
    Docs --> Save
    Save -->|changed| Disk[(.ronf/state.toml, atomic)]
    Ex --> Backup[(.ronf/backup/)]
```

Add/remove decisions use Config + Intent + State only; `FsRead` supplies stat/hash/symlink observations (details: `docs/topics/sync-pipeline.md`).

### Command flow

```mermaid
flowchart LR
    CLI[ronf: 10 commands / TUI] --> Boot[assembly: ports + RepoLock]
    Boot --> Svc[RonfSvc facade]
    Svc --> CR[TomlConfigRepo]
    Svc --> ST[TomlStateRepo]
    Svc --> FR[LocalFileSystem: FsRead/FsWrite/BackupStore]
    Svc --> View[ronf-core/src/view projections]
    View --> Render[cli/render or tui views]
```

## Module navigation

| Crate | Key files | Responsibility |
|---|---|---|
| `ronf-core` | `ids.rs`, `paths.rs`, `mode.rs`, `config.rs`, `intent.rs` | ModName/OptName/ProfileName/NodeId, RepoPath/SystemPath, SyncMode; parsed `Config` with index lookups/leaves/mode chain; `Intent` set |
| `ronf-core` | `plan.rs`, `decide.rs`, `status.rs`, `state.rs`, `report.rs` | PlanAction/Step/Annotation/EntryRef, pure `decide` table, pure status `derive`/aggregate, typed state snapshot, outcomes/docs-diff data |
| `ronf-core` | `ports.rs`, `error.rs`, `reconciler.rs` | ConfigRepo/StateStore/FsRead/FsWrite/BackupStore/ConfigWatch; opaque port errors; `Reconciler::drift` |
| `ronf-core` | `query.rs`, `service/{facade,sync,views,mutation,docs}.rs`, `service/apply/{plan,transaction,executor,backup,record,commit}.rs` | `RonfSvc` facade, `SyncService`, ownership-phased apply transaction, status/list/detail/plan/report projections, docs diff (similar) |
| `ronf-core` | `view/` | `ModListView`/`ModDetailView`/`PlanView`/`ReportView`: one projection shared by CLI and TUI |
| `ronf` | `src/infra/config/{repo,parse,raw,watch}.rs`, `src/infra/state/{store,raw,convert}.rs`, `src/infra/fs/{local,hash,copy}.rs`, `src/infra/{atomic,lock,layout,init}.rs` | toml_edit config writes (atomic via `atomic.rs`), state schema v1 + version check + atomic save, LocalFileSystem (hash/tree/mirror/backup/restore), flock guard, mtime watch, repo layout, init bootstrap |
| `ronf` | `cli/{args,run,output,assembly}.rs`, `cli/cmd_*`, `cli/render/{common,plan,report}.rs`, `cli/tui/` | clap definitions, command dispatch, shared output type, assembly/lock, command implementations, render helpers, TUI reducer/effects/terminal session |
| `ronf-testkit` | `lib.rs` | InMemoryFs/State implementing the ports |

Interface inventories are not repeated here — the source is the fact, `read`/`grep`/`lsp` give it.

## Known behavior and boundaries

- **Directory fingerprint is metadata-only**: `source_fingerprint` for a directory hashes path/type/size/mtime/link destination and never file contents. An edit that preserves size and mtime is invisible to drift; `docs/topics/sync-pipeline.md` documents the trade-off.
- **Directory copy is a mirror**: `FsWrite::copy_tree` removes target entries absent from the source and recreates symlinks; first-sync backup renames the whole existing directory into `.ronf/backup/<id>/<name>`. Symlink-mode over a recorded real directory is `Skip(Failed)` (sync cannot remove it without a backup slot).
- **State schema**: `state.toml` requires `schema_version = 1`; a missing or other value is rejected (`StateVersion` for a parsed wrong version). `docs_cache` stores content only.
- **Backup slot collision**: the backup file is `.ronf/backup/<id>/<target file name>`, so two same-named targets under one id share a slot; the second entry aborts with `BackupSlotOccupied`.
- **`remove` is not one transaction**: it applies the intent (files), rewrites `ronf.toml`, then deletes the state record. A failure in a later step leaves the earlier steps applied; rerun `remove` or `sync`.
- **Exit codes**: any `Outcome::Failed` makes sync/install/uninstall/profile/remove exit 1; plan-only output exits 0.
- **Advisory lock**: mutating commands other than `init` (which bootstraps `.ronf/`) and the TUI hold `.ronf/lock`; a second instance fails with `DomainError::Locked`. `list`, `info` and `sync --plan` do not lock.
- **Coarse state records and intent**: a state record keyed at Mod granularity that is covered by an Opt-granular intent is kept whole (Loop 2 uses `Intent::includes`), so targets belonging to disabled opts of that old record are not removed automatically. A coarse Mod id in `enabled` is dropped by `Intent::without` when one of its opts is removed, so `uninstall <mod>.<opt>` disables the sibling opts and removes their targets. When `enabled` is leaf-granular but `nodes` holds a Mod-keyed record, Loop 1 looks up the Opt record and does not see the coarse record; a renamed or removed target under that Opt is not unlinked automatically.
- **In-place config writes preserve standard tables and comments; inline tables are rewritten**: `ronf.toml` using `mod = { ... }` or `opt = { ... }` loses the sibling declarations in that table when the first mutation rewrites it. Standard `[mod.x]` / `[mod.x.opt.y]` tables and their comments are preserved. An inline `profile = { ... }` table is rejected by profile mutations instead of being overwritten.
- **IO outside ports**: none in core. `cli/tui` owns terminal IO; `crates/ronf/src/infra/init.rs` owns init bootstrap writes.
- **Silent degradation**: drift treats a `target_parent_blocked` error as "not blocked"; empty-directory pruning ignores errors; status treats a target-state error as Broken.
- **`playground/simulate.sh` is a manual acceptance script**: it prints ✓/✗ lines and counts but asserts nothing; every install step carries `|| true`. Read the output.
