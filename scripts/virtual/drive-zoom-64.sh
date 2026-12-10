#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-zoom-64.sh): a bar and three 3 x 1/64 clips on the arrangement, then zoom (Ctrl+wheel at the pointer, the - and + buttons around the view's middle), a 1/64 clip dragged by steps when zoomed in, and a loop range at 1/64.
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
click $ARRANGE1; check "the bar goes on the arrangement" expect_msg '"Loop 1" is on the arrangement at bar 1'
click $ARRANGE2; check "the short clip goes right after the bar" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2'; away; shot 02-short-after-bar
click $ARRANGE2; check "the next one right after its exact end" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2 + 3/64 of a bar'
click $ARRANGE2; check "and the next" expect_msg '"Bar 1 beat 3 · 1/64 ×3" is on the arrangement at bar 2 + 3/32 of a bar'; away; shot 03-three-short-clips-back-to-back
click $VIEW_ARR; away; shot 01-zoom-1-whole-lane
zoom_now() { grep -o '"arrangement": *[0-9.]*' "$out/settings.json" 2>/dev/null | tail -1 | grep -o '[0-9.]*$'; }
click 440 215; away; shot 02-division-1-64
# Ctrl+wheel at the pointer just right of bar 2's start: the place under it stays put
wheel() { xdotool mousemove --window "$win" $1 $2; sleep 0.2; xdotool keydown ctrl; for _ in $(seq $3); do xdotool click $4; sleep 0.08; done; xdotool keyup ctrl; sleep 0.5; }
wheel 73 268 40 4
say "zoom after Ctrl+wheel: $(zoom_now)"
shot 03-ctrl-wheel-zoomed-in
# a 1/64 clip is a comfortable target now: click the first short clip to select it
click 376 267; away; shot 04-1-64-clip-selected
click 450 192; check "▶ nudges it one 1/64 step" expect_msg "Clip 2 starts at bar 2 + 1/64 of a bar"; away; shot 05-nudged-one-step
click 643 192; away
# drag the last short clip two 1/64 steps (96 px at 64x) to the right: it lands on 1/8 of a bar
drag 666 267 700 267 762 267; check "a drag lands on the 1/64 grid" expect_msg "Clip 4 starts at bar 2 + 1/8 of a bar"; away; shot 06-dragged-two-steps
click 636 192; away
# - around the middle of the view three times, then + three times
zoom0=$(zoom_now)
click 581 192; click 581 192; click 581 192; away; shot 07-zoomed-out-three-presses
say "zoom after three - presses: $(zoom_now) (was $zoom0)"
check "three presses of - zoom out by 1.5 each" bash -c "awk -v a=$zoom0 -v b=$(zoom_now) 'BEGIN{r=a/b; exit !(r>3.3 && r<3.5)}'"
click 609 192; click 609 192; click 609 192; away; shot 08-zoomed-back-in
check "three presses of + undo them" bash -c "awk -v a=$zoom0 -v b=$(zoom_now) 'BEGIN{r=a/b; exit !(r>0.99 && r<1.01)}'"
# a loop range on the loop bar snaps to 1/64 steps
drag 300 230 330 230 400 230; check "the loop range snaps to 1/64 steps" expect_msg "Loop bar 2 to bar 2 + "; away; shot 09-loop-range-in-64ths
# 1/8T: the range snaps to triplet steps (a twelfth of a bar)
expect_re() { for _ in $(seq 25); do grep -qE "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
click 497 215; away
drag 240 230 400 230 560 230; check "the loop range snaps to triplet steps" expect_re "Loop bar 2( \\+ [0-9]+/12)? to bar 2 \\+ [0-9]+/12"; away; shot 10-loop-range-in-triplets
# a plain wheel still scrolls the lane sideways (the zoom stays)
before=$(md5sum <"$out/10-loop-range-in-triplets.png"); z0=$(zoom_now)
xdotool mousemove --window "$win" 500 268; sleep 0.2; for _ in 1 2 3 4 5; do xdotool click 5; sleep 0.1; done; sleep 0.4; away; shot 11-plain-wheel-scrolled
check "a plain wheel scrolls the lane" bash -c "[ \"$before\" != \"\$(md5sum <'$out/11-plain-wheel-scrolled.png')\" ]"
check "and does not change the zoom" bash -c "[ \"$z0\" = \"$(zoom_now)\" ]"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
