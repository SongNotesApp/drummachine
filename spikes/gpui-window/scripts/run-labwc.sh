#!/bin/bash
# Runs the spike on native Wayland in a private HEADLESS labwc (floating compositor, xdg-decoration, virtual keyboard and virtual
# pointer protocols), never on the live session: env -i, a private XDG_RUNTIME_DIR, WLR_BACKENDS=headless (no DRM, no libinput, no seat),
# no DISPLAY, WAYLAND_DISPLAY pointing only at that labwc. GPUI renders with the software Vulkan driver (lavapipe, package vulkan-swrast).
# Input comes from wtype (virtual keyboard) and tools/vptr (virtual pointer, build with scripts/build-vptr.sh). NEVER use ydotool: it
# writes to /dev/uinput, which is the live seat.
# Usage: scripts/run-labwc.sh OUT_DIR   (CARGO_TARGET_DIR must point at the build and contain vptr/vptr)
set -uo pipefail
# Never inherit the live session: every child below gets an explicit environment (env -i), and so does vptr.
unset WAYLAND_DISPLAY DISPLAY HYPRLAND_INSTANCE_SIGNATURE
out=$(realpath -m "${1:?usage: run-labwc.sh OUT_DIR}")
mkdir -p "$out"
bin=${CARGO_TARGET_DIR:?set CARGO_TARGET_DIR}/release/spike-gpui-window
vptr=$CARGO_TARGET_DIR/vptr/vptr
[ -x "$vptr" ] || { echo "build tools first: scripts/build-vptr.sh"; exit 1; }
run=$(mktemp -d /tmp/dm-wl.XXXXXX); chmod 700 "$run"
cleanup() { kill "${app:-}" "${lab:-}" 2>/dev/null || true; rm -rf "$run"; }
trap cleanup EXIT
log=$out/app.log; : >"$log"
say() { echo "## $*" | tee -a "$log"; }
E=(env -i PATH=/usr/bin:/bin:/mnt/ext1/tools/inst/bin HOME="$run" XDG_RUNTIME_DIR="$run" LANG=C.UTF-8)
"${E[@]}" WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman labwc >"$out/labwc.log" 2>&1 &
lab=$!
for _ in $(seq 30); do [ -S "$run/wayland-0" ] && break; sleep 0.2; done
[ -S "$run/wayland-0" ] || { echo "labwc did not start"; cat "$out/labwc.log"; exit 1; }
W=("${E[@]}" WAYLAND_DISPLAY=wayland-0)
"${W[@]}" VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json SPIKE_ALLOW_WAYLAND=wayland-0 XDG_CURRENT_DESKTOP="${FAKE_DESKTOP:-}" \
  SPIKE_EXIT_AFTER_MS=120000 RUST_LOG=info "$bin" >>"$log" 2>&1 &
app=$!
for _ in $(seq 60); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; tail -20 "$log"; exit 1; }
sleep 2
say "app pid $app; environment check:"
tr '\0' '\n' <"/proc/$app/environ" | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|VK_DRIVER_FILES)=' | tee -a "$log"
say "compositor: labwc headless, output 1280x720, backend headless (live seat untouched)"
shot() { "${W[@]}" grim "$out/$1.png" && say "screenshot $1.png (private headless labwc)"; }
# Window bounds from the pixels: the bar is #20232a, the body #16181d. Prints "x y w h".
geom() {
  "${W[@]}" grim "$run/g.png"
  local bar body
  bar=$(convert "$run/g.png" -fill black +opaque '#20232a' -trim -format '%w %h %X %Y' info: 2>/dev/null)
  body=$(convert "$run/g.png" -fill black +opaque '#16181d' -trim -format '%w %h %X %Y' info: 2>/dev/null)
  python3 - "$bar" "$body" <<'P'
import sys
bw,bh,bx,by=[int(v.strip('+')) for v in sys.argv[1].split()]
ow,oh,ox,oy=[int(v.strip('+')) for v in sys.argv[2].split()]
print(bx, by, bw, max(by+bh, oy+oh)-by)
P
}
say "initial bounds (x y w h): $(geom)"
shot 01-start
mv() { printf 'abs %s %s\nsleep 150\n' "$1" "$2"; }
say "== Spike 5: keys (wtype virtual keyboard) =="
KB=("${W[@]}" wtype)
say "-- single tap a, s";            "${KB[@]}" a; sleep 0.3; "${KB[@]}" s; sleep 0.4
say "-- held a for 1.2 s (compositor repeat)"; "${KB[@]}" -P a -s 1200 -p a; sleep 0.4
say "-- chord a+s+d+f, held, then released one by one"; "${KB[@]}" -P a -P s -P d -P f -s 400 -p a -s 100 -p d -s 100 -p s -p f; sleep 0.4
say "-- modifiers: ctrl+a, shift+a, alt+a"; "${KB[@]}" -M ctrl a -m ctrl; sleep 0.2; "${KB[@]}" -M shift a -m shift; sleep 0.2; "${KB[@]}" -M alt a -m alt; sleep 0.4
say "-- semicolon, space"; "${KB[@]}" ';'; sleep 0.2; "${KB[@]}" ' '; sleep 0.4
say "== Spike 6: window (virtual pointer) =="
read -r x y w h <<<"$(geom)"
say "-- drag the bar by 120,80 from ($((x + 200)),$((y + 16)))"
printf 'abs %d %d\nsleep 300\ndown\nsleep 200\nrel 10 5\nsleep 150\nrel 30 20\nsleep 150\nrel 40 30\nsleep 150\nrel 40 25\nsleep 150\nup\nsleep 400\n' $((x + 200)) $((y + 16)) | "${W[@]}" "$vptr"
say "bounds before: $x $y $w $h"; say "bounds after:  $(geom)"
read -r x y w h <<<"$(geom)"
say "-- resize from the right edge (+100) and bottom edge (+60)"
printf 'abs %d %d\nsleep 300\ndown\nsleep 200\nrel 50 0\nsleep 150\nrel 50 0\nsleep 200\nup\nsleep 500\n' $((x + w - 2)) $((y + h / 2)) | "${W[@]}" "$vptr"
say "after right-edge drag: $(geom)"
read -r x y w h <<<"$(geom)"
printf 'abs %d %d\nsleep 300\ndown\nsleep 200\nrel 0 30\nsleep 150\nrel 0 30\nsleep 200\nup\nsleep 500\n' $((x + w / 2)) $((y + h - 2)) | "${W[@]}" "$vptr"
say "after bottom-edge drag: $(geom)"
shot 03-moved-resized
read -r x y w h <<<"$(geom)"
btn() { printf 'abs %d %d\nsleep 300\nclick\nsleep 800\n' "$1" "$2" | "${W[@]}" "$vptr"; }
before=$(grep -c '^window-state' "$log")
say "-- maximize (max button), then restore (max button again)"
btn $((x + w - 60)) $((y + 16))
say "after max: bounds $(geom); $(grep '^window-state' "$log" | tail -1)"
shot 04-maximized
read -r x2 y2 w2 h2 <<<"$(geom)"
btn $((x2 + w2 - 60)) $((y2 + 16))
say "after restore: bounds $(geom); $(grep '^window-state' "$log" | tail -1)"
read -r x y w h <<<"$(geom)"
say "-- maximize with a double click on the bar, and again to restore"
printf 'abs %d %d\nsleep 300\nclick\nsleep 90\nclick\nsleep 800\n' $((x + 100)) $((y + 16)) | "${W[@]}" "$vptr"
say "after double-click: bounds $(geom); $(grep '^window-state' "$log" | tail -1)"
read -r x y w h <<<"$(geom)"
printf 'abs %d %d\nsleep 300\nclick\nsleep 90\nclick\nsleep 800\n' $((x + 100)) $((y + 16)) | "${W[@]}" "$vptr"
say "after second double-click: bounds $(geom); $(grep '^window-state' "$log" | tail -1)"
read -r x y w h <<<"$(geom)"
say "-- minimize (min button)"
btn $((x + w - 100)) $((y + 16))
say "toplevels after min: $("${W[@]}" wlrctl toplevel list 2>&1 | tr '\n' ' ')"
say "minimized state seen by compositor: $("${W[@]}" wlrctl toplevel find state:minimized >/dev/null 2>&1 && echo yes || echo no)"
"${W[@]}" wlrctl toplevel focus state:minimized >/dev/null 2>&1; sleep 0.8
say "after re-focus, minimized state: $("${W[@]}" wlrctl toplevel find state:minimized >/dev/null 2>&1 && echo yes || echo no)"
read -r x y w h <<<"$(geom)"
say "-- close (close button)"
btn $((x + w - 20)) $((y + 16))
if kill -0 $app 2>/dev/null; then say "close: process still running"; else say "close: process exited"; fi
say "controls seen: $(grep '^control' "$log" | tr '\n' ' ')"
say "done"
