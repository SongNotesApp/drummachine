#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-scroll.sh): the instruments scroll both ways. At the default size the
# pad columns scroll up and down (a wheel over them) to reach Follow tempo; with 24 pads and 8 bars at 1/32 in a small window the
# loop strip's cells scroll sideways (Shift+wheel) under a fixed column of pad names, with the ruler and the clone buttons in step,
# and its rows scroll up and down (a wheel over the names moves them too); the pad columns scroll sideways. Coordinates are
# client pixels (scroll-coords.sh). DRIVE_MODE=probe stops after the first screenshots.
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=120000 "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowmove "$win" 0 0; xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { xdotool mousemove --window "$win" 5 300; sleep 0.3; xdotool mousemove --window "$win" 6 302; sleep 1; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
wheel() { # wheel X Y BUTTON COUNT [MODIFIER]
  xdotool mousemove --window "$win" "$1" "$2"; sleep 0.2
  [ -n "${5:-}" ] && xdotool keydown "$5"
  for _ in $(seq "$4"); do xdotool click "$3"; sleep 0.05; done
  [ -n "${5:-}" ] && xdotool keyup "$5"
  sleep 0.4
}
# diff A B BOX: how many pixels differ between two screenshots inside BOX (WxH+X+Y)
diff_px() { magick "$out/$1.png" -crop "$3" +repage "$out/a.png"; magick "$out/$2.png" -crop "$3" +repage "$out/b.png"; magick compare -metric AE "$out/a.png" "$out/b.png" null: 2>&1 | cut -d" " -f1; }
moved() { [ "$(diff_px "$@")" != 0 ]; }
still() { [ "$(diff_px "$@")" = 0 ]; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
typein() { click $1 $2; xdotool key BackSpace BackSpace BackSpace; xdotool type --delay 30 "$3"; xdotool key Return; sleep 0.4; }
. "$(dirname "$0")/scroll-coords.sh"
shot 01-default
click $FOLLOW1
check "at the default size the pad columns fit: Follow tempo is in view" expect_msg "Pad 1 follows the tempo"
click $RES_32
typein $BARS_FIELD 8
check "8 bars" expect_msg "Loop: 8 bars"
typein $PADS_FIELD 24
check "24 pads" expect_msg "24 pads"
xdotool windowsize "$win" 1100 720; sleep 1.5
shot 02-720
wheel $PADS_720 5 8
shot 02-720-pads-down
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
click $FOLLOW1_720
check "a shorter window: the pad columns scroll down to Follow tempo" expect_msg "Pad 1 keeps its own length"
xdotool windowsize "$win" 900 640; sleep 1.5
shot 03-small
wheel $STRIP_CELLS 5 8 shift
shot 04-strip-sideways
check "Shift+wheel scrolls the loop strip's cells sideways" moved 03-small 04-strip-sideways "$CELLS_BOX"
check "the pad names stay put while the cells scroll sideways" still 03-small 04-strip-sideways "$NAMES_BOX"
wheel $STRIP_NAMES 5 6
shot 05-strip-down
check "a wheel over the names scrolls the rows (names and cells) down" moved 04-strip-sideways 05-strip-down "$NAMES_BOX"
check "and the cells move with them" moved 04-strip-sideways 05-strip-down "$CELLS_BOX"
wheel $PADS_SMALL 5 10 shift
shot 06-pads-sideways
check "Shift+wheel scrolls the pad columns sideways" moved 05-strip-down 06-pads-sideways "$PADS_BOX"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ]
