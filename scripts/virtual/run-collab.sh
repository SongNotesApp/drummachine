#!/bin/bash
# C5 with real windows, in a virtual X server only (never the live desktop): env -i, a private XDG_RUNTIME_DIR, no inherited
# DISPLAY or WAYLAND_DISPLAY, a private PipeWire with a null sink. Two collab windows (a host and a guest, each with its own
# local registry, as two people on two machines would have) and the guest's drum machine in collab mode.
# Usage: scripts/virtual/run-collab.sh OUT_DIR COLLAB_BIN   (CARGO_TARGET_DIR must hold the desktop build: cargo build -p drummachine-desktop;
#   COLLAB_BIN is the collab app, built in its own repo with cargo build -p collab-desktop)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$(realpath -m "${1:?usage: run-collab.sh OUT_DIR COLLAB_BIN}")
collab=$(realpath "${2:?usage: run-collab.sh OUT_DIR COLLAB_BIN}")
rm -rf "$out"; mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/${PROFILE:-debug}/drummachine-desktop
[ -x "$bin" ] && [ -x "$collab" ] || { echo "build the drum machine and the collab app first" >&2; exit 2; }
pw=$("$here/private-pipewire.sh")
cleanup() { kill "$(cat "$pw/pid")" "$(cat "$pw/wp.pid")" 2>/dev/null || true; rm -rf "$pw"; }
trap cleanup EXIT
mkdir -p "$pw/home"
env -i PATH=/usr/bin:/bin HOME="$pw/home" XDG_RUNTIME_DIR="$pw" PIPEWIRE_RUNTIME_DIR="$pw" PIPEWIRE_REMOTE=pipewire-dm LANG=C.UTF-8 \
  STOP_AT="${STOP_AT:-}" xvfb-run -a -s "-screen 0 1600x1000x24 -nolisten tcp" dbus-run-session -- "$here/drive-collab.sh" "$out" "$bin" "$collab"
