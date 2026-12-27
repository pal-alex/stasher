#!/bin/bash
set -eu
cd "$(dirname "$0")/.."
export STASHER_BIN=${STASHER_BIN:-"$PWD/target/debug/stasher"}
if [ "${1:-}" != --isolated ]; then
    export XDG_RUNTIME_DIR=$(mktemp -d)
    trap 'rm -r -- "$XDG_RUNTIME_DIR"' EXIT
    export STASHER_ISOLATED=1
    xvfb-run -a -s '-screen 0 1280x900x24' dbus-run-session --config-file="$PWD/tests/session.conf" -- tests/smoke.sh --isolated
    exit
fi
: "${STASHER_ISOLATED:?Run tests/smoke.sh without arguments}"
export XDG_DATA_HOME="$XDG_RUNTIME_DIR/data" XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config" XDG_CACHE_HOME="$XDG_RUNTIME_DIR/cache"
export NO_AT_BRIDGE=1 XDG_SESSION_TYPE=x11 GTK_A11Y=none GSK_RENDERER=cairo
# Share temporary terminal shortcuts with Stasher, even without GNOME Terminal installed.
export GSETTINGS_BACKEND=keyfile GSETTINGS_SCHEMA_DIR="$XDG_RUNTIME_DIR"
glib-compile-schemas --strict --targetdir="$GSETTINGS_SCHEMA_DIR" tests
# Mint-Y styles every label inside a selected row, including the preview.
if [ -f /usr/share/themes/Mint-Y/gtk-4.0/gtk.css ]; then
    export GTK_THEME=${GTK_THEME:-Mint-Y}
fi
metacity --no-composite >"$XDG_RUNTIME_DIR/wm.log" 2>&1 &
wm=$!
"$STASHER_BIN" daemon &
daemon=$!
trap 'kill "$daemon" "$wm" 2>/dev/null || true' EXIT
for i in {1..150}; do
    kill -0 "$daemon"
    if [ -s "$XDG_DATA_HOME/stasher/history.db" ]; then break; fi
    sleep 0.1
done
test -s "$XDG_DATA_HOME/stasher/history.db"
/usr/bin/python3 tests/smoke.py
