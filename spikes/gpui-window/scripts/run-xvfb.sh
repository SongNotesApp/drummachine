#!/bin/bash
# Runs the spike in a virtual X server only, never on the live desktop: env -i, a private XDG_RUNTIME_DIR,
# no inherited DISPLAY or WAYLAND_DISPLAY, a private PipeWire with a null sink (nothing audible), openbox (or WM=xfwm4) as the
# window manager. Usage: scripts/run-xvfb.sh OUT_DIR   (CARGO_TARGET_DIR must point at the build)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-xvfb.sh OUT_DIR}")
mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/release/spike-gpui-window
pw=$("$here/../../audio-cpal/scripts/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm \
  LANG=C.UTF-8 XDG_CURRENT_DESKTOP="${FAKE_DESKTOP:-}" COMPOSITOR="${COMPOSITOR:-}" WM="${WM:-openbox}" SPIKE_BUFFER="${SPIKE_BUFFER:-256}" DRIVE_MODE="${DRIVE_MODE:-full}" \
  xvfb-run -a -s "-screen 0 1280x800x24 -nolisten tcp" dbus-run-session -- "$here/drive.sh" "$out" "$bin"
