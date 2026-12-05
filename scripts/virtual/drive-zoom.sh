#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-zoom.sh): lane zoom and the loop range on the division. Lines a loop up at 1/16, zooms the arrangement in with + and Ctrl+wheel, drags the clip a few sixteenths in, loops a range typed as a fraction of a bar. Coordinates are client pixels of the 1100x830 window.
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
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=90000 "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1
say "environment of the app:"
tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PIPEWIRE_RUNTIME_DIR)=' | tee -a "$report"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { sleep 0.4; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
drag() { xdotool mousemove --window "$win" $1 $2; sleep 0.15; xdotool mousedown 1; sleep 0.2
  xdotool mousemove --window "$win" $(( ($1 + $3) / 2 )) $4; sleep 0.2; xdotool mousemove --window "$win" $3 $4; sleep 0.3; xdotool mouseup 1; sleep 0.4; }
shot 00-start
click 981 303; check "Save loop" expect_msg 'Saved "Loop 1" to the bank'
click 134 191; sleep 0.4
click 1037 374; check "+ on Loop 1 lines it up" expect_msg '"Loop 1" is on the arrangement at bar 1'
click 296 215; check "picking 1/16 sets the division" expect_msg "Arrangement snaps to 1/16 of a bar"
click 564 192; click 564 192; click 564 192; sleep 0.3; shot 01-zoom-buttons
xdotool mousemove --window "$win" 300 270; sleep 0.2; xdotool keydown ctrl; for _ in 1 2 3; do xdotool click 4; sleep 0.1; done; xdotool keyup ctrl; sleep 0.4; shot 02-ctrl-wheel
drag 100 268 56 268; check "a zoomed-in sixteenth is draggable" expect_msg "Clip 1 starts at bar 1 + 3/16 of a bar"
click 334 99; sleep 0.3
xdotool key l; check "L loops the arrangement" expect_msg "Looping bar 1 to bar"; shot 03-loop
click 820 193; xdotool key ctrl+a; sleep 0.1; xdotool type --delay 60 "1 + 3/16"; sleep 0.2; shot 04-typing; xdotool key Return
check "the loop start takes a fraction of a bar" expect_msg "Loop bar 1 + 3/16 to bar 5"; shot 05-loop-fraction
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "no panic" bash -c "! grep -q panicked '$log'"
exit $fail
