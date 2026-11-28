# ronf

Declarative dotfiles sync manager: `ronf.toml` declares source→target mappings plus mod/opt/profile grouping, the user picks the set to enable, a reconciler turns that into an action plan and executes it, and the sync facts land in `.ronf/state.toml`. Rust nightly / edition 2024, workspace crates `ronf-core` (types, decisions, ports, services) and `ronf` (cli/bin, plus the toml/fs/lock adapters under `src/infra`); `ronf-testkit` holds in-memory ports.

## Commands

- Toolchain: Rust **nightly**, channel pinned by `rust-toolchain.toml` (no dated revision, so builds are not bit-reproducible across nightly bumps)
- Formatting (`rustfmt.toml`): `group_imports = "StdExternalCrate"`, `imports_granularity = "Crate"`
- Build / check / test: `cargo build -p ronf` / `cargo check --workspace --all-targets` (keep it warning-free) / `cargo test --workspace`
- Release packaging: `./build.sh` (requires `zig` and `cargo-zigbuild`; reads the version via `cargo pkgid -p ronf`; default target `x86_64-unknown-linux-gnu` with a glibc 2.17 baseline; tarballs plus `SHA256SUMS` land in `dist/`)
- Manual acceptance: `playground/simulate.sh` (build first; the script calls `../target/debug/ronf` from `playground/`) — `setup.sh` creates pre-existing target files, then the scripted mods (fish/starship/nvim/tmux/kde) are installed, `sync --yes` runs, symlink targets and the backup count are checked, `uninstall` is checked for restoration, and a second `install` + `sync` is checked for duplicate backups. The script asserts nothing, so read the output.
- Interactive acceptance: `cd playground && ../target/debug/ronf` (no argument starts the TUI)

## Code style

<CRITICAL>
- **Same-turn docs**: any code change updates the docs its triggers hit in the same turn; when a doc and the implementation disagree the implementation is the fact and the doc is corrected (code changed, doc unchanged = delivery defect)
- **Comments are the last resort**: refactor first (better names / extracted functions) so the comment becomes unnecessary; a comment carries only invariants, non-obvious why, contract edges, traps — design prose belongs in docs
- **Artifacts state current facts only**: a reverted or superseded approach never existed — comments and docs carry no "previously", "once", "no longer"
- **Commits are user-initiated**; creating or changing issues/PRs/comments/tracking entries needs the user's explicit consent first
- No credentials, personal data, trade secrets, or internal network details in docs or tracking
</CRITICAL>

Layering and dependency direction, type and error strategy, encapsulation, anchor discipline: `docs/CONVENTIONS.md`. Domain vocabulary: `docs/CONTEXT.md`. The general engineering philosophy and the Rust rules behind them come from the `h-agent-docs` skill's `references/engineering-philosophy.md` and `references/rust-craft.md`.

## Testing

- Contract changes ship with tests; tests assert external behavior only (command output, state derivation, FS effects, state persistence), never implementation details
- Sandboxing: end-to-end tests use `tempfile::TempDir` with targets inside the TempDir (`crates/ronf/tests/basic_flow.rs:tmp_target`); decision tests use `ronf-testkit`'s `InMemoryFs` (`crates/ronf-core/tests/drift.rs`) and never touch the real FS
- After changing the sync pipeline, backup/restore semantics, or state derivation run `cargo test --workspace` and `playground/simulate.sh`

## Docs navigation (trigger → must read)

|Change|Must read|
|---|---|
|sync pipeline / Reconciler / Executor / Backup / Docs mechanics|`docs/topics/sync-pipeline.md`|
|`ronf.toml` / `state.toml` schema or backup layout|`docs/topics/persistence.md`|
|CLI commands / TUI / status display|`docs/topics/ui.md`|
|new or changed domain concept, term|`docs/CONTEXT.md` (update the glossary in the same turn)|
|layer boundaries / types and error strategy / abstraction trade-offs|`docs/CONVENTIONS.md`|
|leftover concepts, known behavior limits|`docs/architecture.md` "Known behavior and boundaries"|

## Commits

- Semantic prefix (`feat:` / `fix:` / `docs:` / `chore:` / `refactor:` / `test:` / `perf:` / `ci:`) + one-line header + short body, in Chinese
- Describe the diff against the previous commit: what changed and why; no session narrative; no em dash; avoid marketing words
