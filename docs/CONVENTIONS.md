# CONVENTIONS — project conventions

Authority for the conventions this project follows: layer boundaries, types and error strategy, encapsulation and abstraction timing, tests, and documentation records. Mechanism details live in `docs/topics/`; term definitions in `docs/CONTEXT.md`. Deviations the code currently has are named in `docs/architecture.md` "Known behavior and boundaries".

## Layering and dependency direction

- One-way dependency: `ronf → ronf-core`; `ronf` (cli) owns the adapters under `crates/ronf/src/infra` and composes core. Core has no IO, framework, or UI dependency — the service layer reaches the filesystem only through `crates/ronf-core/src/ports.rs` (`FsRead`/`FsWrite`/`BackupStore`).
- The adapters under `crates/ronf/src/infra` implement core's port traits (`ConfigRepo`, `StateStore`, `FsRead`, `FsWrite`, `BackupStore`, `ConfigWatch`); core exposes `RonfSvc`; cli is the composition root (`crates/ronf/src/cli/assembly.rs`) and never reaches through the facade to a port implementation.
- Layer by "what do you depend on", split modules by "why do they change"; cross a layer only through a narrow interface (trait/function signature) and never hand an internal type (`SyncService`, `SyncExecutor`, `Reconciler`) to the layer above.
- Minimal public API plus information hiding: `RonfSvc` fields are private, capabilities are exposed as methods.

## Types and explicitness

- Wrap domain identifiers in newtypes — `NodeId`, `RepoPath`, `SystemPath`, `ProfileName`; a signature never uses a bare `String`/`PathBuf` to mean a domain concept.
- Encode business values as enums — `PlanAction`/`Step`, `EntryStatus`, `SkipReason`, `Outcome`, `SyncMode`, `SelectionAction`; no magic strings or numbers. UI-local vocabulary (`Tone`, the TUI's `LastResult`) is presentation, not a domain value.
- Variant classification lives in one named accessor per question: `PlanAction` fields, `NodeId::mod_name()`, `SyncMode::label()`, `EntryStatus::aggregate()`, `crates/ronf/src/cli/render/common.rs:entry_icon()`, `Intent::covers/includes`. A new variant is handled in the accessor, not at every call site.
- Enum text comes from the enum itself (strum `Display`/`IntoStaticStr`, `label()` wrappers), not from string literals at call sites; when a type carries both serde and strum naming, the spellings match (`SyncMode`: `#[serde(rename_all = "lowercase")]` + `#[strum(serialize_all = "lowercase")]`).
- Domain rules have a single implementation shared by display and execution: `crates/ronf-core/src/config.rs:Config::leaves` (Mod → leaves), `Config::mode_for` (the mode chain), `crates/ronf-core/src/decide.rs:decide` (drift decision table), `crates/ronf-core/src/status.rs:derive` (status precedence), `crates/ronf-core/src/view/` (one presentation projection; annotations travel on `PlanAction`). Display and execution must never each carry their own copy of a decision.
- Unreachable branches use `expect("<reason>")`; core paths do not use `unwrap()`. `split_name` validates `-n/--name` through `NodeId::try_from`; generated names use the target file name.

## Error strategy

- Pure core modules use a thiserror enum, `DomainError`; port failures are opaque `DomainError::Port` boxes. The core service layer and cli/bin use anyhow for orchestration context.
- Contract failures fail fast: missing data is a breach, so `?`/`bail!`. No defensive fallbacks and no silent defaults — an unknown mode string and a failed `~` expansion both error instead of degrading.
- Failures stay visible: a single entry's IO error must not abort the whole sync, but it must reach the plan/report (`Skip` with a reason, or `Outcome::Failed`). Decision paths do not drop errors with `let _ =` / `unwrap_or(false)`. Existing exceptions — status derivation treating IO errors conservatively, drift's `target_parent_blocked` failure, empty-dir cleanup, and status deriving Broken from a target-state error — are listed in `docs/architecture.md`; keep that list closed.
- Swallowing an error is allowed only for scenarios confirmed to have no impact (terminal restoration), and the reason is stated at the call site.

## Encapsulation and abstraction timing

- Any procedural or chained logic longer than two steps becomes a named function immediately: the intent goes into the name, the implementation stays in the body. A reusable abstraction waits until the third common case is clear (Rule of Three) — duplication is cheaper than the wrong abstraction.
- Bind resource lifetime to scope: `let _guard =`, never `let _ =`; deterministic cleanup lives in `Drop` (`crates/ronf/src/cli/tui/terminal.rs:TerminalSession`, `crates/ronf/src/infra/lock.rs:RepoLock`). State/config writes are explicit `commit`-style calls into `crates/ronf/src/infra/atomic.rs`.
- Separate decision from IO: **decisions** (when to back up/restore/prune, which actions enter the plan) stay in pure core logic, **IO** stays in the `FsRead`/`FsWrite`/`BackupStore` implementation — which is what makes decisions unit-testable with `crates/ronf-testkit/src/lib.rs:InMemoryFs`.

## Paths and config

- `ronf.toml` must be in cwd, there is no upward search; paths go through `crates/ronf/src/infra/layout.rs:RonfLayout`.
- `ronf.toml` is the user's declaration (hand-editable); `.ronf/` is machine state (never committed, never hand-edited).

## Tests

- Assert external behavior only: command output, state derivation, FS effects, persisted state. Never implementation details.
- Sandbox everything: end-to-end tests put targets inside a `tempfile::TempDir`; decision-level tests use `crates/ronf-testkit/src/lib.rs:InMemoryFs`. `Reconciler` only takes `FsRead`, so a drift test cannot write by construction.

## Doc anchors and records

- References always use `file:symbol` (with module path), never line numbers — those go stale.
- The change record has no separate artifact: a change that forms a behavioral contract is carried by the same-turn doc update plus the Git commit. The test is whether observable behavior, an interface, the persisted format, or domain semantics changed.
- Decisions live in the document that owns them: mechanism trade-offs in `docs/topics/<topic>.md`, architecture and known limits in `docs/architecture.md`. No `adr/`.
