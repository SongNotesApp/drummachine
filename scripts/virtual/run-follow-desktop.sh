#!/bin/bash
# P6e with real windows, in a virtual X server only (never the live desktop): env -i, a private XDG_RUNTIME_DIR (so a private
# registry), no inherited DISPLAY or WAYLAND_DISPLAY, a private PipeWire with a null sink. Window A (output both) and window B (output
# none, the engine on its own clock) open one project with --follow; B finds it locked by A and opens it read only. The headless master
# (the master example) starts both, follows them and records a take.
# Usage: scripts/virtual/run-follow-desktop.sh OUT_DIR   (CARGO_TARGET_DIR must hold the desktop build and the release examples:
#   cargo build -p drummachine-desktop && cargo build --release -p drummachine-live --examples; PROFILE=release picks a release desktop)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-follow-desktop.sh OUT_DIR}")
rm -rf "$out"; mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/${PROFILE:-debug}/drummachine-desktop
ex=$CARGO_TARGET_DIR/release/examples
[ -x "$bin" ] && [ -x "$ex/master" ] && [ -x "$ex/starter" ] || { echo "build the desktop and the release examples first" >&2; exit 2; }
pw=$("$here/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm LANG=C.UTF-8 \
  SECONDS_REC="${SECONDS_REC:-8}" xvfb-run -a -s "-screen 0 1280x900x24 -nolisten tcp" dbus-run-session -- "$here/drive-follow-desktop.sh" "$out" "$bin" "$ex"
