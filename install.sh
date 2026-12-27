#!/bin/sh
# Install for this user, either from the repository or a binary distribution.
set -eu
cd "$(dirname "$0")"
if [ -f Cargo.toml ]; then
    cargo build --locked --release
    binary="${CARGO_TARGET_DIR:-target}/release/heliummint"
else
    binary=./heliummint
fi
"$binary" --version
dest="$HOME/.local/bin/heliummint"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 "$binary" "$dest"
install -Dm644 assets/heliummint.png "$data/icons/hicolor/256x256/apps/heliummint.png"
install -Dm644 LICENSE "$data/doc/heliummint/LICENSE"
install -Dm644 assets/lucide/LICENSE "$data/doc/heliummint/LICENSE.lucide"
install -Dm644 docs/MCP.md "$data/doc/heliummint/MCP.md"
if [ -d notices ]; then
    cp -R notices "$data/doc/heliummint/"
fi
mkdir -p "$data/applications"
desktop="$data/applications/heliummint.desktop"
escaped=$(printf '%s' "$dest" | sed -e 's/[%]/%%/g' -e 's/["$\x60\\]/\\\\&/g')
cat > "$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Helium Mint
GenericName=Code Editor
GenericName[ru]=Редактор кода
Comment=Edit code and launch local coding assistants
Comment[ru]=Редактирование кода и запуск локальных ассистентов
Exec="$escaped" -- %F
Icon=heliummint
StartupWMClass=Heliummint
Terminal=false
Categories=Development;IDE;TextEditor;
MimeType=text/plain;text/x-python;text/x-rust;application/json;text/markdown;
Keywords=Code;Editor;Rust;MCP;
DESKTOP
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$data/applications" || true
fi
printf 'Запускайте Helium Mint через меню приложений или командой "%s" .\n' "$dest"
