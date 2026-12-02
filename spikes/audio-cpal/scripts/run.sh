#!/bin/sh
# Run the spike against a private PipeWire (started and stopped here), with a clean environment.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dir=$("$here/private-pipewire.sh")
trap 'kill $(cat "$dir/pid") $(cat "$dir/wp.pid") 2>/dev/null; rm -rf "$dir"' EXIT
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/release/spike-audio-cpal
env -i DM_LOAD="${DM_LOAD:-}" PATH=/usr/bin HOME="$dir" XDG_RUNTIME_DIR="$dir" PIPEWIRE_RUNTIME_DIR="$dir" PIPEWIRE_REMOTE=pipewire-dm "$bin" "$@"
