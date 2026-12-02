#!/bin/bash
# Builds tools/vptr (the virtual-pointer driver) into $1 (default: $CARGO_TARGET_DIR/vptr).
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/vptr}
mkdir -p "$out"
wayland-scanner client-header "$here/tools/wlr-virtual-pointer-unstable-v1.xml" "$out/wlr-virtual-pointer-unstable-v1-client-protocol.h"
wayland-scanner private-code "$here/tools/wlr-virtual-pointer-unstable-v1.xml" "$out/wlr-virtual-pointer-unstable-v1-protocol.c"
cc -O1 -I"$out" -o "$out/vptr" "$here/tools/vptr.c" "$out/wlr-virtual-pointer-unstable-v1-protocol.c" $(pkg-config --cflags --libs wayland-client)
echo "$out/vptr"
