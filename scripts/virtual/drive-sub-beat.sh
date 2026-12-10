#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-sub-beat.sh): at 1/64 a drag over the bar header picks a run of
# 1/64 steps and a click picks one, each saved to the bank at its exact length; the one-step loop loads onto the strip (no bar numbers,
# its step still picks) and Bars makes it a bar again; at 1/16T a pick snaps to triplet steps. DRIVE_MODE=probe stops after the first
# screenshot. Coordinates are client-area pixels of the 1100x830 window (sub-beat-coords.sh, bank-coords.sh).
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
click $RES_64; check "1/64 gives 64 steps a bar" expect_msg "1/64: 64 steps a bar"; away
shot 01-sixty-fourths
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
drag $STEP_B3_1 $STEP_B3_2 $STEP_B3_3; check "a drag over three 1/64 steps picks them" expect_msg "Bar 1 beat 3 · 1/64 ×3 picked"; away; shot 02-three-steps-picked
click $STEPS_SAVE; check "Save to bank saves them at their length" expect_msg 'Saved bar 1 beat 3 · 1/64 ×3 to the bank as "Bar 1 beat 3 · 1/64 ×3"'; away; shot 03-three-steps-saved
click $STEP_B2_5; check "a click picks one 1/64 step" expect_msg "Bar 1 beat 2 step 5 · 1/64 picked"; away; shot 04-one-step-picked
click $STEPS_SAVE_ONE; check "and saves it" expect_msg 'Saved bar 1 beat 2 step 5 · 1/64 to the bank as "Bar 1 beat 2 step 5 · 1/64"'; away
click $SAVED2; check "a click loads the one-step loop" expect_msg 'Loaded "Bar 1 beat 2 step 5 · 1/64" onto the loop strip'; away; shot 05-one-step-loop
click $ONE_STEP; check "its one step picks (no bar numbers on a loop that is not whole bars)" expect_msg "Bar 1 beat 1 · 1/64 picked"; away; shot 06-one-step-loop-picked
click $STEPS_CLEAR
click $SAVED1; check "the three-step loop loads" expect_msg 'Loaded "Bar 1 beat 3 · 1/64 ×3" onto the loop strip'; away; shot 07-three-step-loop
click $BARS_MORE; check "+ makes it a bar again, the three steps repeated" expect_msg "Loop: 1 bar ("; away; shot 08-back-to-a-bar
click $RES_16T; check "1/16T gives 24 steps a bar" expect_msg "1/16T: 24 steps a bar"; away
drag $T_STEP_B2_2 $T_STEP_B2_2N $T_STEP_B2_3; check "a drag at 1/16T picks triplet steps" expect_msg "Bar 1 beat 2 step 2 · 1/16T ×2 picked"; away; shot 09-triplets-picked
click $STEPS_SAVE_T; check "and saves them at 320 ticks" expect_msg 'Saved bar 1 beat 2 step 2 · 1/16T ×2 to the bank as "Bar 1 beat 2 step 2 · 1/16T ×2"'; away; shot 10-triplets-saved
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
