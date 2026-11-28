# ronf

[中文](docs/README.zh.md)

Keep a dotfiles repo in place from one manifest. `ronf.toml` maps repo sources to system targets; `ronf sync` links or copies them, backs up existing targets on first sync, and records the result in `.ronf/state.toml` so uninstall can restore them.

## Install

x86_64 Linux, glibc 2.17 or newer. Download `ronf-<version>-x86_64-unknown-linux-gnu` from Releases and put it on `PATH`; `SHA256SUMS` verifies the binary.

From source:

```bash
cargo install --git https://github.com/hmeqo/ronf.git
```

## Quick start

```bash
ronf init
$EDITOR ronf.toml
ronf sync
```

`ronf` with no arguments opens the interactive UI. `ronf sync --plan` previews the plan without changing anything.

## Commands

| Command | Action |
|---|---|
| `ronf` | Open the TUI |
| `ronf init` | Create `ronf.toml` and `.ronf/` |
| `ronf map -n name source target` | Declare an existing repo path |
| `ronf add -n name source target` | Move a system path into the repo, declare, enable, sync |
| `ronf install <mod\|mod.opt>` | Enable and apply |
| `ronf uninstall <mod\|mod.opt>` | Disable and restore backups |
| `ronf sync [--plan]` | Apply pending changes |
| `ronf list`, `ronf info <mod>` | Show current state |
| `ronf remove <mod\|mod.opt>` | Uninstall and delete the declaration |
| `ronf profile add\|remove\|apply\|list` | Manage profiles |

Any failed entry makes `sync`, `install`, `uninstall`, `remove` and `profile apply` exit with status 1.

## Configuration

`ronf.toml` must be in the current directory.

- A mod groups files or directories; each `entries` item names a repo `source` and a system `target`.
- `mode` is optional: `symlink` (default) or `copy` (mirror a file or directory tree, removing target entries absent from the source).
- An opt is a separately installable part of a mod; a mod without opts installs as a whole.
- A profile names a group of mods for switching sets at once.
- `source` is relative to the repo; `target` accepts `~` and `$VAR`.

```toml
[mod.myapp]
entries = [
  { source = "data/myapp/app.toml", target = "~/.config/myapp/app.toml" },
]
docs = { packages = ["myapp"], notes = ["restart myapp to apply"] }

[mod.kde.opt.base]
entries = [
  { source = "data/kde/kdeglobals", target = "~/.kde/kdeglobals" },
]

[mod.kde.opt.yakuake]
mode = "copy"
entries = [
  { source = "data/kde/yakuakerc", target = "~/.kde/yakuakerc" },
]

[profile.desktop]
mods = ["myapp", "kde"]
```

## Behavior

- First sync backs up an existing real file or directory into `.ronf/backup/`; later syncs update the target in place.
- `.ronf/state.toml` is machine-written and records what ronf owns; `uninstall` and `remove` use it to restore backups.
- Mutating commands other than `init`, and the TUI, hold `.ronf/lock`; a second instance fails fast.
- `sync --plan` and `list` do not write state.

## Development

```bash
cargo test --workspace
playground/simulate.sh          # manual end-to-end run
./build.sh                      # zig + cargo-zigbuild; artifacts in dist/
```

The repo pins nightly for rustfmt; the crate itself compiles on stable.
