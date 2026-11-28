# Ronf domain context

A declarative dotfiles sync manager: the user declares config sources and targets in `ronf.toml`, picks the set to enable, the system reconciles that into an action plan and executes it, and persists the sync facts under `.ronf/`.

## Language

### Core sync domain

**NodeId**:
A two-level path identifier, `Mod("kitty")` or `Opt("kde","base")`; Display serializes it as `"x"` / `"x.y"`.
_Avoid_: "node id" for an opt alone (NodeId identifies Mods and Opts), "path" (it is not a filesystem path).

**SyncUnit**:
A leaf sync unit that owns entries — a mod without opts sits at Mod level, a mod with opts has one unit per opt; state records are keyed by it.
_Avoid_: "node" (NodeId is the identifier type, SyncUnit is a granularity), "leaf" (colloquial; use the full name when the reference is unclear).

**Entry**:
The smallest sync unit, a `source → target + mode` triple; mode is inherited (entry → opt → mod → default Symlink).
_Avoid_: "config item" (Config is the whole declaration).

**Config**:
What the user declares in `ronf.toml`: mod / opt / entry / profile / docs.
_Avoid_: "config file" (use the file name when pointing at `ronf.toml` itself).

**Intent**:
The set of SyncUnits that should be enabled, `enabled: BTreeSet<NodeId>`, normally at leaf granularity; a preserved coarse Mod id covers its opts and `without` drops it when one of those opts is removed. `covers(id)` propagates Mod→Opt, `includes(id)` aggregates in reverse (is a Mod covered by any of its Opts).
_Avoid_: "selection" (UI slang), "config" (a declaration is not an intent).

**State**:
The snapshot of sync facts (`.ronf/state.toml`): top-level `enabled` (a serialized NodeId array; domain `BTreeSet`) is the single source of truth for what is enabled (the persisted projection of an applied intent); it is followed by `nodes` (NodeRecord: target→hash) + `docs_cache` (content only) + `backups`.
_Avoid_: bare "status" (confused with EntryStatus and the status display).

**FS**:
The filesystem reality; `Reconciler::drift` validates it through the `FsRead` port (`source_fingerprint` / `target_state` / `source_exists` / `target_parent_blocked`), while the executor writes through `FsWrite` and backs up through `BackupStore`.
_Avoid_: "the filesystem" as an implementation detail (FS is one of the four sources, not plumbing).

**SyncPlan**:
The action list one drift produces: `actions` of type `PlanAction` (`Step` + `EntryRef` + `Annotation`), `selections` (node-level install/uninstall preview) and `docs` (raw docs snapshots; the service renders the diff).
_Avoid_: "plan" as a process, "diff" (the docs diff is a separate mechanism).

**PlanAction**:
The smallest planned operation: `Step` (Link/Copy/Unlink/Remove/Skip), the `EntryRef` it acts on, and an `Annotation` (`Update`/`Backup`/`Restore`) computed once at planning time.
_Avoid_: "step" (a PlanAction is a type, not a flow position).

**SyncMode**:
How a file is synced: `Symlink` / `Copy`, lowercase in both serde and strum.
_Avoid_: bare "mode" (SyncMode means file sync mode specifically).

**EntryStatus**:
The derived state of one entry, five values: Synced / Pending / Broken / SourceMissing / Disabled; node level aggregates with `aggregate` (worst wins, empty or all-Disabled → Synced). Stale nodes are a separate view concept, not an entry status.
_Avoid_: bare "status" (confused with State).

### Organization

**Mod**:
A mod in the config: `[mod.x]`, holding entries, tags, docs and an opt sub-table.
_Avoid_: "module" (confused with a code module).

**Opt**:
A part under a mod: `[mod.x.opt.y]`, with its own entries and mode override.
_Avoid_: "part" (CLI vocabulary, see Flagged ambiguities).

**Profile**:
A named set of mods; applying it expands to leaves and sets the intent.
_Avoid_: "preset".

### Facts

**BackupRecord**:
A backup fact `(id, target_path, backup_path)`; a Remove prefers restoring it.
_Avoid_: "backup file" (the record is metadata, the file lives in `.ronf/backup/`).

**DocsRecord**:
The mod docs cache `(mod_name, content)`; `Reconciler::drift` compares content and `service/docs.rs` renders the line diff.
_Avoid_: bare "docs" (docs are declared in config, DocsRecord lives in state).

**Stale**:
A node absent from config but still recorded in state; `sync` removes it in Loop 2.
_Avoid_: "orphan" (in this document an orphan is a leftover backup file with no record).

## Relationships

- One **Mod** holds several **Opts** and several **Entries** (mod-level entries)
- One **Opt** holds several **Entries**
- One **Entry** relates to exactly one source (RepoPath) and one target (SystemPath)
- One **SyncUnit** is exactly one leaf **NodeId** (a single-part Mod → Mod level; a multi-part Mod → one per Opt)
- One **SyncUnit** holds several **Entries**
- One **Intent** consists of several enabled **SyncUnits**
- One **SyncUnit** maps to at most one **NodeRecord** — only when it has synced entries
- One **Mod** has at most one **DocsRecord**
- One **(id, target)** pair has at most one **BackupRecord** (a SyncUnit with several entries can hold several)
- One **Profile** names several **Mods**
- One **EntryStatus** belongs to exactly one **Entry**; a node's displayed status is the aggregation of that node's **EntryStatus** values

## Example dialogue

> **Dev:** "After install, does the intent store leaves or Mods?"
> **Domain expert:** "Leaf SyncUnits. `ronf install kde` expands into its three Opts; but `covers` keeps Mod→Opt propagation, so a Mod that slipped into the intent still covers its child Opts."
>
> **Dev:** "The user changed the content of a copy target — why does status still show ✓?"
> **Domain expert:** "Status derivation reads state plus light FS (stat/read_link level, no hashing): not enabled → Disabled; a missing source → SourceMissing; no state record → Pending; a target whose parent path is blocked, a real file in a symlink slot, or a directory in a symlink slot → Broken (sync cannot fix it); a directory in a copy slot is Synced; a missing, dangling or mis-pointed symlink → Pending (relinkable); otherwise Synced. Content changes (hash mismatch) are outside the status check — only `Reconciler::drift` verifies with an FS hash during sync, and that is what rebuilds it."
>
> **Dev:** "This backup was made during install, right?"
> **Domain expert:** "A backup depends only on whether it is the first sync: the planner attaches `Annotation::Backup` when state has no (id, target) record and the target is a real file or directory (shown as `(backup existing path)`); a change to an already-synced target is overwritten directly. Symlinks are never backed up; directories are backed up whole. An occupied backup slot aborts that entry rather than overwrite the old backup. A backup file removed by hand → the Remove path just deletes; an `Unlink` clears the BackupRecord and leaves the file as an orphan."
>
> **Dev:** "Why does the plan draw `~` on that link instead of `+`?"
> **Domain expert:** "`~` means state already has a record for the same (id, target) (in-place modify), `+` is a first add; deletions always draw `-` (Unlink and Remove alike, told apart by the group header and annotations). A moved target draws two lines, `- old` and `+ new`, never merged."

## Flagged ambiguities

- **"state" has three senses**: Config (declaration), State (facts), FS (reality) — one source each in the four-source model, kept apart in the glossary (State / Config / FS). State's top-level key is `enabled`; the word `intent` is reserved for the domain type `Intent` and for the in-memory expectation (which may hold unsynced toggles).
- **"part" vs Opt**: the CLI and its commands call `kde.konsole` a part (parameter names such as `RemoveArgs` keep it); the code type is `Opt`. Ruling: code and docs say **Opt**; the CLI keeps its existing field names.
- **`SyncUnit` vs `NodeId`**: SyncUnit is the granularity that owns entries, NodeId is the identifier type; a mod without entries (a pure container) is not a SyncUnit. State records are stored per SyncUnit and identified by NodeId.
- **Three "status-like" types**: `SyncMode` is the file sync mode, `EntryStatus` is an entry's derived state, `ChangeKind` is the plan's display classification. Ruling: use each by its own name, never abbreviate to "status".
