# ui — CLI and TUI interaction semantics

## Overview

Ten CLI commands (`init`/`map`/`add`/`remove`/`install`/`uninstall`/`sync`/`info`/`list`/`profile`) plus a TUI when run without arguments. Arguments and key bindings live in code (`cli/args.rs` / `cli/tui/state.rs:AppState`, read the source) — this document keeps behavior semantics, display scope and interaction boundaries.

## Design

### Global rules

- Every command except `init` treats cwd as the repo root (no `-C`/repo argument): a missing `ronf.toml` errors and points at `ronf init`. Domain errors exit with code 1; clap usage errors are handled by clap itself and exit with its own code.
- Node names in arguments are parsed by `ronf-core/src/ids.rs:NodeId::try_from` (`install`/`uninstall`/`remove`/`info`; `a.b` = Opt, a second dot is rejected).
- **A per-entry `Failed` outcome exits with status 1** for `sync`/`install`/`uninstall`/`remove`/`profile apply`. `Skipped` (e.g. missing source) stays 0.
- Display vocabulary has one source in `cli/render/` (`common.rs`: `Tone`, `entry_line`, icons, `diff_line`; `plan.rs`: headers and `render_plan`; `report.rs`: `render_report`). Commands produce data or call the shared lines; the TUI consumes the same `ronf-core/src/view` projection with its own ratatui styling.
- Each output block is collected into a `Vec<String>` and printed at once (atomic, pipe-safe, unit-testable). The exception is the interactive `sync` path, which must flush the plan preview before `Proceed?` and prints cancellation notices directly.
- UI text is English.

### Command semantics

| Command | Semantics that code alone does not show |
|---|---|
| `init` | The only command that does not load `ronf.toml`. Idempotent: an existing `ronf.toml` / `.ronf/` is reported, never overwritten; it checks `.gitignore` for `.ronf` and prints next steps. It never touches state or targets. |
| `map <source> <target>` | Declaration only: writes `ronf.toml` and never touches the target. `-n/--name` is validated as `mod` or `mod.opt` (`a.b.c` errors); otherwise the name is the target's file name (fallback `config`). `-s/--symlink`, `-c/--copy` (symlink wins when both are given; neither → no `mode` field is written). |
| `add <source> <target>` | Shares its argument struct with `map`. An existing target is `rename`d into the repo as the source, the declaration is written, and the entry is enabled and synced immediately (state recorded). A declaration failure rolls the rename back. A mod-level entry is rejected when the named mod already has opts and `-n <mod>.<opt>` is missing. Without `-s/-c` no mode is written; the run uses the config chain (entry → opt → mod, default Symlink) and reports `symlink created` or `copy done` accordingly. |
| `remove <mod\|mod.opt>` | One command does the whole job in `RonfSvc::remove_node`: apply the intent without the node (Remove + restore backups) → delete the declaration → delete the node record/docs_cache/enabled id and save. It prints `restored {n} entries` only for actual backup restores; a node that does not exist errors explicitly. |
| `install <mod\|mod.opt>` | Immediately runs `enable_node` (expand leaves → add to intent → `apply_intent`). Without an argument it errors and lists the installable (intent-uncovered) mods. It counts Linked/Copied only (`AlreadySynced` is not a failure); failures are listed with reasons and summarized as `installed {x} of {y} entries`; an install that was already in sync still prints `installed 0 entries`. |
| `uninstall <mod\|mod.opt>` | Immediately runs `disable_node` (Remove + `apply_intent`, restoring backups). Without an argument it errors and lists installed mods. Failures are listed and summarized as `uninstalled {x} of {y} entries`; any `Failed` exits 1, symmetric with `install`. |
| `sync` | See below. |
| `info <mod\|mod.opt>` | Read-only. A `{id} (enabled\|disabled)` header plus entry details (Mod granularity aggregates mod-level entries and one group per opt; `mod.opt` lists only that opt) plus mod-level docs (packages/notes). An empty mod prints `(no entries)`. |
| `list` | Read-only and never writes a file. `-p/--profile` and `--installed` (combinable). One line per mod: aggregated status icon (worst of the node) + tags + entry count, with a line of opt names below. An empty result prints `(empty)` (a `-p` naming a missing profile is silently empty). Details belong to `info`. |
| `profile add\|remove\|list\|apply` | `add` rejects an empty mod list and validates non-empty names; `remove` is silent for a missing name; `list`'s empty state is `(no profiles)`; `apply` runs immediately — switch (replace every selection) or `--add` (merge with `Intent::union`) against the state-snapshot intent, removals converging through Loop 2. A profile with no mods errors instead of applying an empty selection. |

### sync semantics

- Flow: `drift_plan` → `PlanView` preview (`Changes by module:` + module headers `{mod}  ({install|uninstall|sync} — {n} entries)` + part headers/entry lines + docs diff) → `--plan` returns without applying → Confirm → `apply_intent` → `ReportView`.
- **Confirmation**: `-y/--yes` skips Confirm (the way to script, and for non-TTY use); the default is yes (a bare Enter applies); cancelling (`Esc`/`n`) prints `cancelled`; **no confirmation available** (no TTY, for instance) prints `cancelled (no confirmation available)` and cancels — it fails closed.
- **No-change branch**: no module change and no docs change → prints `Everything is already in sync`. With `--plan` it returns without applying; a normal `sync` still calls `apply_intent` to converge empty-shell nodes (the dirty check decides whether anything is written).
- The execution report has three parts: the `ronf sync complete` header → action lines (icons and tones: `✓` green linked/copied, `↩` yellow restored, `-` red unlinked/removed, `•` dim up to date, `◯` yellow skipped, `✗` red failed; the parenthesized annotation carries the outcome label on success and the reason on skip/failure) → a docs section (the diff computed **before** execution) → a notes section (`ℹ` lines).
- **Notes are filtered to intent-covered mods** (`ronf-core/src/service/apply/commit.rs:collect_notes`), matching the docs section.
- A docs-only change still prints the `Changes by module:` section (with nothing under it).

### Status and display (shared by CLI and TUI)

- **Status derivation** (`ronf-core/src/query.rs:QueryService::status` → `entry_row`, stat/read_link level, no hashing):
  1. not enabled → `Disabled` (whatever history exists)
  2. a missing source → `SourceMissing` (checked before the state record)
  3. no state record → `Pending`
  4. the target's parent path occupied by a file → `Broken` (create must fail)
  5. by `TargetState`: missing → `Pending`; a symlink pointing at the source → `Synced`, dangling/mis-pointed → `Pending`; File/Dir under Copy mode → `Synced`, File/Dir in a symlink slot or an observation error → `Broken`
- **Broken is reserved for what sync cannot repair cleanly**. Stale nodes are a separate view section, not an `EntryStatus`.
- Icons and tones have one source, `cli/render/common.rs:entry_icon`: `✓` green Synced, `◯` yellow Pending·SourceMissing, `✗` red Broken, `·` dim Disabled. Aggregation is `ronf-core/src/status.rs:EntryStatus::aggregate`.
- The TUI maps `Tone` to `Color` only through `cli/tui/theme.rs:Palette::tone_color`; the palette lives in `Palette`, not scattered across panes.
- **CLI and TUI take their intent from different places**: the CLI uses the state snapshot (`Intent::from_state`), the TUI uses in-memory intent — an unsynced toggle shows up immediately in the TUI but only after a write for the CLI.
- **Plan line semantics** (`cli/render/plan.rs:plan_row_line`; mixed actions in one module resolve to Install > Uninstall > Sync): `+` green = Link/Copy without a record; `~` yellow = Link/Copy with an existing record (`Annotation::Update`); `-` red = Unlink/Remove; `◯` yellow = skipped (reason shown); up-to-date rows are omitted from the plan and appear only in the report as `•`. A moved target draws two lines.
- **Backups and restores are visible before execution**: `(backup existing path)` and `(restore backup)` come from `Annotation` on `PlanAction`; execution consumes the same annotation instead of recomputing the decision.
- An empty mod (0 entries) shows `mod  (install — 0 entries)` instead of pretending to be up to date.

### TUI

Three panes are always visible (tree on the left, Detail above Plan on the right) with a one-line footer; `Tab`/`⇧Tab` move focus between them and only change which border is highlighted. Titles are ` Mods `/` Detail `/` Plan ({n}) ` (n = modules + Σentries + mods with docs changes, an approximation).

Keys:

- Normal: `q` quit, `?` help, `/` search (clears the filter each time it opens), `Tab`/`⇧Tab` focus, `Esc` clears the filter and the message (never closes a pane, never quits)
- Tree: `j/k/↑/↓` move (skipping the stale separator), `g/G` first/last, `Ctrl+d/u` half page (tree height / 2), `Space` toggle (on a Header row it toggles the whole mod), `h` fold (on a Part it folds the owning mod and moves the cursor to its Header), `l` unfold (Header only), `s` sync, `p` open the profile overlay
- Search input: `Enter` confirms (**the filter stays active** but the footer stops advertising it); `Esc` exits and clears; every other key (including `q`/`Tab`/`j`) is swallowed — `q` is just a filter character here
- Help overlay: `Esc`/`q`/`?` close it, other keys are swallowed
- Profile overlay: `j/k` move, `Enter`/`Space` switch (replace every selection), `a` add (merge, stacking with current selections), `Esc` close; no `q` binding; the `(none)` row clears back to manual mode (pressing `a` on it does nothing)

Boundaries that are easy to get wrong:

- **Focus model**: with focus on Detail/Plan only `j/k/↑/↓` act on that pane; **every other key still reaches the tree handler** — `Space`/`h`/`l`/`g`/`G`/`Ctrl+d`/`Ctrl+u` always act on the tree, and `s`/`p` are always global. Scroll offsets change only on scroll keys; switching panes, moving the cursor and syncing never reset them.
- **Tree row model**: Mod (no opts) / Header (has opts) / Part / Separator (`stale (config removed)`) / Stale rows; the order follows config name order and the stale section is appended at the end (Stale rows are selectable but not toggleable). Row glyphs and entry glyphs are two sets: fold/unfold `▸`/`▾`, cursor `▶` (only while the pane is focused), `◌` for a disabled Mod or Part row (enabledness comes from in-memory intent), and `entry_icon` glyphs for an enabled Mod or Part row. Header rows always draw the fold glyph regardless of enabledness, Stale rows always `✗`, and the Separator has no glyph.
- **Filtering**: the needle is `filter.trim().to_lowercase()`, matched against mod name / opt name / entry source and target substrings, with the stale section matching on id. While a filter is active, folding is ignored and only matching opts are shown.
- **Plan pane**: a drift error shows `⚠ {error}`; with no content it shows ` ─ all up to date ─ `; it renders `PlanView`/`PlanRow` with the same order and annotations as the CLI (`cli/tui/plan.rs`).
- **Detail pane**: a Stale row shows `(config removed)` plus how many tracked files this sync will remove; other rows have a `{id} (enabled|disabled)` header (by in-memory intent); Mod granularity aggregates mod entries + groups for opts that have entries + mod docs, Opt granularity lists only that opt's entries; an entry row is icon + fixed-width source (truncated with an ellipsis, aligned by display width) + target + status note (`(broken)` / `(source missing)`).
- **Footer**: with a message the whole line is colored by `LastResult` (`SyncOk` green / `SyncFailed` bold red / `Info` cyan) in `AppState`; without one it renders the profile badge (white on cyan when `active_profile` matches), the counts and the key hints. In search mode `/{filter} search` replaces the badge; an open overlay swaps in the overlay's keys.
- **Counts** (`crates/ronf-core/src/view/common.rs:counts`, rendered by `cli/tui/footer.rs`): `synced` counts Synced only; `to sync` counts Pending only (selected but not synced) and appears above 0; `stale` counts stale nodes, not entries, and appears above 0. Broken/SourceMissing/Disabled are never counted — missing entries get skipped by drift, so counting them would overstate.
- **`active_profile` is an honest test**: it compares the in-memory intent against each profile's leaf set (both normalized through `Config::leaves`) and only shows the badge / `◉` on exact set equality; no "last switch origin" field is read. It is always None without profiles, and **an empty profile matches an empty intent**.
- **In-memory intent**: toggle / profile switch / add change only `app.intent` (restored at startup by `Intent::from_state`); quitting discards unsynced changes; only `s` calls `apply_intent`.
- **`s` commits unconditionally**: there is no "has a non-Skip action" gate — "intent changed but no file action" (disabling an empty node, re-enabling a synced node) runs the full commit too, and the server-side dirty check decides whether anything is written. The message derives from the report: nothing at all → `No changes to sync`; docs only → `Sync complete: docs updated`; intent only → `Sync complete: intent updated`; actions → `Sync complete: {n} actions`; failure → `Sync failed: {e}`.
- **Message lifetime**: any key press clears the previous message (a message lives until the next key), covering messages from sync, hot reload and profile actions.
- **Hot reload**: each 100ms tick checks `ronf.toml`'s mtime; on change `RonfSvc` reloads config + state through the ports and the plan/view are recomputed, messaging `ronf.toml reloaded`. A failed reload shows the error in red and is retried on the next tick. The profile list is part of the per-frame `ViewData`, so it refreshes too. The terminal is restored by `TerminalSession` on every exit path.
- The event loop handles key Press events only (holding a key does not repeat) and polls for a redraw every 100ms.

## Boundaries

- The CLI calls `RonfSvc` and does not reach past the facade; `init` delegates to `crates/ronf/src/infra/init.rs` and `add` to `FsWrite::adopt`.
- Read-only commands: `list`, `info`, `sync --plan` (no state write). Commands that write config or state: `init`, `map`, `add`, `remove`, `install`, `uninstall`, `sync` (normal), `profile add/remove/apply`. Mutating commands other than `init` and the TUI hold `.ronf/lock`.
- CLI verbs are the user's mental model (install/uninstall = file effects), while `enable_node`/`disable_node`/`Intent` in the domain are intent semantics and state.toml's top-level `enabled` follows facts — three names, each true to its own level, deliberately not unified.
- Only node status expressible by `EntryStatus::aggregate` is handled; there is no byte-level content comparison (see `docs/topics/sync-pipeline.md`).

## Trade-offs

- **Three panes on one screen with focus switching** (rather than routing between screens): Plan/Detail stay visible so selection changes are immediately visible, and `Tab` only moves the border.
- **One projection in `crates/ronf-core/src/view/`**: the TUI derives list/counts/detail from one status pass per frame; CLI commands build only the projection they need. Both render through `crates/ronf/src/cli/render/` or their own styling.
- **The preview must be flushed before confirmation**: `sync`'s plan preview and execution report are two separately printed buffers; merging them would leave the user answering `Proceed?` against a blank screen.
- **UI text is English.**

## Pitfalls

- A failed `add` declaration triggers a rename-back; if that also fails the error names both failures.
- "Focus is in Detail/Plan, so `Space`/`h`/`l` work there" is wrong: those keys always act on the tree.
- After `Enter` in search the filter is still active but the footer does not advertise it; press `Esc` to clear it.
- A profile with no mods, or naming a mod absent from `ronf.toml`, cannot be loaded; the TUI reports `has no mods` / `references unknown mod`, and `profile apply` rejects the same profiles.
- A disabled Mod or Part row draws `◌` while `entry_icon`'s Disabled glyph is `·` — do not mix the two sets.
- `ronf help <command>` from `--help` does not work (`disable_help_subcommand = true`); use `ronf <command> --help`.
