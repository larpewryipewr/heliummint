#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release
bin="${CARGO_TARGET_DIR:-target}/release/heliummint"
version=$("$bin" --version | awk '{print $NF}')
name="Helium-Mint-$version-linux-$(uname -m)"
mkdir -p dist
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
base="$stage/Helium-Mint"
mkdir -p "$base/assets/lucide" "$base/docs"
install -m755 "$bin" "$base/heliummint"
cp install.sh LICENSE README.md "$base/"
cp docs/MCP.md docs/editor.png "$base/docs/"
cp assets/heliummint.png "$base/assets/"
cp assets/lucide/LICENSE "$base/assets/lucide/"
python3 scripts/notices.py "$base/notices"
tar -czf "dist/$name.tar.gz" -C "$stage" Helium-Mint
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
printf '%s\n' "dist/$name.tar.gz"
