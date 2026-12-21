#!/usr/bin/env bash
# Called inside a private Xvfb and D-Bus session, both locally and on CI.
set -euo pipefail
export XDG_CURRENT_DESKTOP=GNOME GTK_MODULES=gail:atk-bridge NO_AT_BRIDGE=0
dbus-update-activation-environment DISPLAY XDG_CURRENT_DESKTOP GTK_MODULES NO_AT_BRIDGE
openbox > "${TMPDIR:-/tmp}/rssr-wm-$$.log" 2>&1 &
wm=$!
trap 'kill "$wm" 2>/dev/null || true' EXIT
/usr/bin/python3 scripts/native_ui/linux.py --binary target/debug/rssr-app --fixture-bin target/debug/examples/browser_fixture_library --output "${1:?new evidence directory}"
