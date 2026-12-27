#!/bin/sh
# Run in a private Xvfb display. The project is disposable.
set -eu
temp=$(mktemp -d)
export HOME="$temp" GDK_BACKEND=x11 NO_AT_BRIDGE=1 GSETTINGS_BACKEND=memory
printf 'fn main() {}\n' > "$temp/test.rs"
"$1" "$temp" "$temp/test.rs" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; rm -rf "$temp"' EXIT
window=$(timeout 15s xdotool search --sync --onlyvisible --name 'test.rs.*Helium Mint' | head -n1)
test -n "$window"
xdotool windowfocus "$window"
sleep 0.6
xdotool key ctrl+Home
xdotool type --delay 35 '// Mint'
xdotool key Return ctrl+s
sleep 0.6
grep -q '^// Mint' "$temp/test.rs"
grep -q '^fn main()' "$temp/test.rs"
kill -0 "$pid"
echo 'GTK open, edit and save passed'
