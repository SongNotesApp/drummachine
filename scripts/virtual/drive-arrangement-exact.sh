#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-arrangement-exact.sh): a bar and three 1/64 steps picked from it go to the bank; Add to arrangement puts the short clip right after the last one's exact end (bar 2, then +3/64 of a bar, then +3/32), and the arrangement plays.
# DRIVE_MODE=probe stops after the first screenshot. Coordinates are client-area pixels of the 1100x830 window (bank-coords.sh, sub-beat-coords.sh).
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
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { sleep 0.4; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
away() { xdotool mousemove --window "$win" 900 120; sleep 0.3; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
drag() { xdotool mousemove --window "$win" $1 $2; sleep 0.15; xdotool mousedown 1; sleep 0.2; xdotool mousemove --window "$win" $3 $4; sleep 0.3; xdotool mousemove --window "$win" $5 $6; sleep 0.3; xdotool mouseup 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/bank-coords.sh"
. "$(dirname "$0")/sub-beat-coords.sh"
ARRANGE1="1037 336" ARRANGE2="1037 406"   # (after the first clip the arrangement panel opens and pushes the bank down) # + on the two saved loops (this layout has the bank rows lower than bank-coords.sh)
click $RES_64; check "1/64 gives 64 steps a bar" expect_msg "1/64: 64 steps a bar"; away
click 988 291; check "the bar is saved" expect_msg 'Saved "Loop 1" to the bank'
drag $STEP_B3_1 $STEP_B3_2 $STEP_B3_3; check "three 1/64 steps are picked" expect_msg "Bar 1 beat 3 · 1/64 ×3 picked"; away
click $STEPS_SAVE; check "and saved" expect_msg 'Saved bar 1 beat 3 · 1/64 ×3 to the bank as "Bar 1 beat 3 · 1/64 ×3"'; away
shot 01-bank-bar-and-three-steps
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
click $ARRANGE1; check "the bar goes on the arrangement" expect_msg '"Loop 1" is on the arrangement at bar 1'
click $ARRANGE2; check "the short clip goes right after the bar" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2'; away; shot 02-short-after-bar
click $ARRANGE2; check "the next one right after its exact end" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2 + 3/64 of a bar'
click $ARRANGE2; check "and the next" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2 + 3/32 of a bar'; away; shot 03-three-short-clips-back-to-back
click $VIEW_ARR; xdotool key space; sleep 2.0; shot 04-arrangement-playing; xdotool key space; sleep 0.3
check "nothing went wrong playing it" bash -c "! grep -q 'message: the arrangement is empty' '$log'"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
