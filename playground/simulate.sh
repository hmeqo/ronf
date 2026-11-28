#!/usr/bin/env bash
# Full end-to-end playground simulation
set -euo pipefail

cd "$(dirname "$0")"
RONF="../target/debug/ronf"

if [ ! -x "$RONF" ]; then
  echo "error: $RONF not built. Run 'cargo build -p ronf' first." >&2
  exit 1
fi

echo "=== 1. Setup: create pre-existing config files ==="
./setup.sh

echo ""
echo "=== 2. Install mods ==="
# 只装 ronf.toml 的一部分 mod：kitty 已声明，但脚本不安装它
$RONF install fish 2>&1 || true
$RONF install starship 2>&1 || true
$RONF install nvim 2>&1 || true
$RONF install tmux 2>&1 || true
$RONF install kde 2>&1 || true

echo ""
echo "=== 3. First sync: backup originals + create symlinks ==="
$RONF sync --yes 2>&1

echo ""
echo "=== 4. Verify: symlinks point to data/ ==="
for f in target/fish/config.fish target/starship.toml target/nvim/init.lua target/tmux/tmux.conf target/kdeglobals; do
  target=$(readlink "$f" 2>/dev/null || echo "(not a symlink)")
  echo "  $f -> $target"
done

echo ""
echo "=== 5. Verify: backup files exist ==="
COUNT=$(find .ronf/backup -type f 2>/dev/null | wc -l)
echo "  $COUNT backup files in .ronf/backup/"

echo ""
echo "=== 6. Installed entries after sync ==="
$RONF list --installed 2>&1

echo ""
echo "=== 7. Uninstall fish + sync ==="
$RONF uninstall fish 2>&1
$RONF sync --yes 2>&1

echo ""
echo "=== 8. Verify: fish restored original content ==="
if grep -q "ORIGINAL" target/fish/config.fish 2>/dev/null; then
  echo "  ✓ fish/config.fish restored to original"
else
  echo "  ✗ fish/config.fish NOT restored"
  cat target/fish/config.fish
fi

echo ""
echo "=== 9. Verify: other mods still symlinked ==="
for f in target/starship.toml target/tmux/tmux.conf; do
  if [ -L "$f" ]; then echo "  ✓ $f is symlink"; else echo "  ✗ $f is NOT symlink"; fi
done

echo ""
echo "=== 10. Install fish + sync ==="
$RONF install fish 2>&1
$RONF sync --yes 2>&1

echo ""
echo "=== 11. Verify: fish re-linked (no duplicate backup) ==="
if [ -e target/fish/config.fish ]; then
  echo "  ✓ target/fish/config.fish exists ($(readlink target/fish/config.fish 2>/dev/null || echo "copy mode: real file"))"
else
  echo "  ✗ fish/config.fish missing"
fi
BK=$(find .ronf/backup -type f 2>/dev/null | wc -l)
echo "  $BK backup files (re-sync should not add new backups)"

echo ""
echo "=== 12. Final installed ==="
$RONF list --installed 2>&1

echo ""
echo "=== ALL DONE ==="