#!/bin/bash
# Runs two drum machines playing along with each other (record-along) in a virtual X server only, never on the live desktop: env -i, a private XDG_RUNTIME_DIR, no inherited DISPLAY or
# WAYLAND_DISPLAY, a private PipeWire with a null sink (nothing audible), openbox as the window manager (scripts/virtual/openbox-rc.xml, no window frames).
# Usage: scripts/virtual/run-along.sh OUT_DIR    (CARGO_TARGET_DIR must hold the debug or release build; PROFILE=release picks release)
# Variables: FAKE_DESKTOP sets XDG_CURRENT_DESKTOP (for the tiling controls), BUFFER sets the device buffer in frames, TAPS the latency taps.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-along.sh OUT_DIR}")
mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/${PROFILE:-debug}/drummachine-desktop
[ -x "$bin" ] || { echo "no binary at $bin (cargo build -p drummachine-desktop)" >&2; exit 2; }
pw=$("$here/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm \
  LANG=C.UTF-8 XDG_CURRENT_DESKTOP="${FAKE_DESKTOP:-}" BUFFER="${BUFFER:-256}" TAPS="${TAPS:-30}" A_EXIT_MS="${A_EXIT_MS:-50000}" \
  xvfb-run -a -s "-screen 0 1280x900x24 -nolisten tcp" dbus-run-session -- "$here/drive-along.sh" "$out" "$bin"
