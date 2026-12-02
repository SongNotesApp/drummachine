#!/bin/bash
# Runs the spike on native Wayland in a private headless weston (GL renderer on the GPU, offscreen; pixman fails, see docs), never on the live
# session: env -i, a private XDG_RUNTIME_DIR, no DISPLAY, WAYLAND_DISPLAY pointing only at that weston.
# Usage: scripts/run-weston.sh OUT_DIR [SECONDS]
set -euo pipefail
out=$(realpath -m "${1:?usage: run-weston.sh OUT_DIR [SECONDS]}")
secs=${2:-8}
mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/release/spike-gpui-window
run=$(mktemp -d /tmp/dm-wl.XXXXXX); chmod 700 "$run"
cleanup() { kill "${app:-}" "${wes:-}" 2>/dev/null || true; rm -rf "$run"; }
trap cleanup EXIT
env -i PATH=/usr/bin:/bin HOME="$run" XDG_RUNTIME_DIR="$run" LANG=C.UTF-8 \
  weston --backend=headless --renderer="${WESTON_RENDERER:-gl}" --fake-seat --socket=dm-wl --width=1280 --height=800 >"$out/weston.log" 2>&1 &
wes=$!
for _ in $(seq 30); do [ -S "$run/dm-wl" ] && break; sleep 0.2; done
[ -S "$run/dm-wl" ] || { echo "weston did not start"; cat "$out/weston.log"; exit 1; }
env -i PATH=/usr/bin:/bin HOME="$run" XDG_RUNTIME_DIR="$run" LANG=C.UTF-8 WAYLAND_DISPLAY=dm-wl SPIKE_ALLOW_WAYLAND=dm-wl \
  XDG_CURRENT_DESKTOP="${FAKE_DESKTOP:-}" SPIKE_EXIT_AFTER_MS=$((secs * 1000)) RUST_LOG=info "$bin" >"$out/app.log" 2>&1 &
app=$!
sleep 1
echo "app environment:"; tr '\0' '\n' <"/proc/$app/environ" | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=' | tee "$out/env.txt"
echo "wtype attempt:" | tee -a "$out/wtype.txt"
env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$run" WAYLAND_DISPLAY=dm-wl wtype a 2>&1 | tee -a "$out/wtype.txt" || true
wait "$app" || true
