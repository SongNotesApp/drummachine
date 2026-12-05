#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-loop-backing.sh): with a backing track loaded, the Loop view plays it
# under the loop strip from where the playhead was parked in the arrangement (bar 5 here), running on by default; Repeat section and
# Off switch it. Needs ffmpeg (a synthetic 128 BPM groove of 12 bars). DRIVE_MODE=probe stops after the Loop view screenshot.
# Coordinates are client-area pixels of the 1100x830 window (backing-coords.sh).
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
wav="$out/Jam 128.wav"
ffmpeg -y -v error -f lavfi -i "aevalsrc='0.8*exp(-14*mod(t,0.46875))*sin(2*PI*(50+90*exp(-30*mod(t,0.46875)))*mod(t,0.46875))+0.25*(random(0)*2-1)*exp(-40*mod(t+0.46875,0.9375))+0.12*(random(1)*2-1)*exp(-90*mod(t+0.234375,0.46875))+0.25*sin(2*PI*(55+11*floor(mod(t/1.875,4)))*t)*exp(-2*mod(t,0.9375))':s=44100:d=22.5" -ac 1 "$wav" || { say "no demo WAV (ffmpeg)"; exit 1; }
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=90000 "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
# The tempo notice and the backing panel add about 80 px on top (the content runs past 980): give the window room for its natural layout (backing-coords.sh),
# otherwise the pads and the loop strip give up height and scroll, and the buttons below move up.
xdotool windowsize "$win" 1100 1100; sleep 1.5
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { xdotool mousemove --window "$win" 600 5; sleep 0.3; xdotool mousemove --window "$win" 610 8; sleep 1.2; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/backing-coords.sh"
click $LANE_ARRANGEMENT
click $BACKING_ADD; sleep 3.7
xdotool key ctrl+a; xdotool type --delay 20 "$wav"; xdotool key Return
check "the track loads" expect_msg "Backing track Jam 128 loaded"
click $RULER_BAR5
click $VIEW_LOOP

xdotool key space; sleep 3
shot 01-loop-with-backing
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
xdotool key space
click $LOOP_BACKING_REPEAT
check "Repeat section" expect_msg "The same stretch of the backing track repeats under every trip"
click $LOOP_BACKING_REPEAT
check "back to running on" expect_msg "The backing track runs on under the loop"
click $LOOP_BACKING_ON
check "off" expect_msg "The loop plays without the backing track"
click $LOOP_BACKING_ON
check "on again, from bar 5" expect_msg "The backing track plays under the loop from bar 5"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ]
