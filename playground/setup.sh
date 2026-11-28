#!/usr/bin/env bash
# Create pre-existing config files (simulating user's ~/.config/)
set -euo pipefail

cd "$(dirname "$0")"
rm -rf target .ronf/

create() { mkdir -p "$(dirname "$1")" && echo "$2" > "$1"; }

create target/kitty/kitty.conf            "# ORIGINAL: kitty/kitty.conf (pre-ronf)"
create target/fish/config.fish            "# ORIGINAL: fish/config.fish (pre-ronf)"
create target/fish/fish_variables         "# ORIGINAL: fish/fish_variables (pre-ronf)"
create target/fish/functions/fish_prompt.fish "# ORIGINAL: fish/functions/fish_prompt.fish (pre-ronf)"
create target/starship.toml               "# ORIGINAL: starship.toml (pre-ronf)"
create target/nvim/init.lua               "# ORIGINAL: nvim/init.lua (pre-ronf)"
create target/tmux/tmux.conf              "# ORIGINAL: tmux/tmux.conf (pre-ronf)"
create target/kdeglobals                  "# ORIGINAL: kde/kdeglobals (pre-ronf)"
create target/kwinrc                      "# ORIGINAL: kde/kwinrc (pre-ronf)"
create target/konsolerc                   "# ORIGINAL: kde/konsolerc (pre-ronf)"
create target/yakuakerc                   "# ORIGINAL: kde/yakuakerc (pre-ronf)"

echo "Pre-existing target files:"
find target -type f | sort
