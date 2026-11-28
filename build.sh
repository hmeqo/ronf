#!/usr/bin/env bash
# Usage: ./build.sh [target ...]; release binaries and SHA256SUMS land in dist/.
# Default target: x86_64-unknown-linux-gnu (glibc 2.17 baseline).
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"

version=$(cargo pkgid -p ronf | sed 's/.*#//')
glibc=2.17
targets=("$@")
if [ ${#targets[@]} -eq 0 ]; then
    targets=(x86_64-unknown-linux-gnu)
fi

mkdir -p dist
rm -f dist/*
for target in "${targets[@]}"; do
    echo "=== Building $target ==="
    zig_target=$target
    case $target in
        *-linux-gnu) zig_target=$target.$glibc ;;
    esac
    cargo zigbuild --release --locked --target "$zig_target" -p ronf

    ext=""
    case $target in
        *windows*) ext=.exe ;;
    esac

    name=ronf-$version-$target
    cp "target/$target/release/ronf$ext" "dist/$name"
done

(cd dist && sha256sum ./* > SHA256SUMS)
echo "=== Done: dist/ ==="
