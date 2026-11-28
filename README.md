# ronf

dotfiles sync manager: write "repo path → system path" pairs in `ronf.toml`, and `ronf sync` links (or copies) them there. If a file or directory already exists at that path, the first sync backs it up instead of overwriting it.

Chinese version: [docs/README.zh.md](docs/README.zh.md)

## Install

Prebuilt binaries are attached to [releases](https://github.com/hmeqo/ronf/releases/latest). Download `ronf-<version>-x86_64-unknown-linux-gnu` and put it on `PATH`; `SHA256SUMS` covers the binary.

Supported: `x86_64-unknown-linux-gnu`, glibc 2.17 or newer.

From source:

```bash
cargo install --git https://github.com/hmeqo/ronf.git      # install the `ronf` binary
```

From a clone, `cargo install --path crates/ronf` installs the same binary, or `cargo build --release -p ronf` just builds it to `target/release/ronf`.

For a packaged binary with the glibc 2.17 baseline, run `./build.sh` (requires `zig` and `cargo-zigbuild`); artifacts land in `dist/`.

Mutating commands other than `init` and the interactive UI hold an advisory lock (`.ronf/lock`), so a second instance fails fast instead of corrupting state.

The repo pins nightly in `rust-toolchain.toml`: the rustfmt config needs it, while the crate itself compiles on stable too.

## Usage

```bash
ronf                    # no arguments: the interactive UI
ronf install myapp      # install a mod
ronf sync               # make pending changes take effect
ronf uninstall myapp    # uninstall and restore the previous backups
```

`ronf list` / `ronf info <mod>` show the current state, `ronf <command> --help` the arguments. `ronf sync --plan` prints the plan without applying it; any entry failure makes the command exit with status 1.

## Configuration

Two ways: edit `ronf.toml`, or use the commands below.

### ronf.toml

`ronf.toml` says which files go where:

- a mod is a group of files or directories; each `entries` item names the repo `source` and the system `target`
- `mode` is optional: `symlink` by default (link a file or a whole directory), or `copy` (copy the file or mirror the whole directory tree, removing target entries absent from the source)
- a mod can be split into opts that are installed and uninstalled one by one; a mod without opts installs as a whole
- a profile is a name for a group of mods, handy for switching a whole set at once
- `source` is relative to the repo; `target` accepts `~` and `$VAR`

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

### Commands

```bash
ronf init               # create ronf.toml and .ronf/
ronf map -n myapp data/myapp.toml ~/.config/myapp/config.toml   # add a "repo path → system path" pair
ronf add -n myapp data/myapp.toml ~/.config/myapp/config.toml   # move the existing path into the repo, declare, enable and sync it
ronf remove myapp       # uninstall its files, restore backups, delete the declaration
```

