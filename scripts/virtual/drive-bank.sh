#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-bank.sh): R2b, the loop bank and the arrangement. Saves a one-bar
# loop, grows the loop to two bars and saves it too, lines both up on the arrangement, plays the arrangement, nudges and drags a clip
# (and undoes the drag), records with a saved loop clicked in (it goes in from the next bar), loads a saved loop onto the strip and
# removes one. Each step is checked against the app's messages; screenshots go to OUT_DIR. DRIVE_MODE=probe stops after the first
# screenshot. Coordinates are client-area pixels of the 1100x830 window (bank-coords.sh).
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
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
. "$(dirname "$0")/bank-coords.sh"
. "$(dirname "$0")/bars-coords.sh"

say "== save two loops and line them up =="
click $BANK_SAVE; check "Save loop saves the strip" expect_msg 'Saved "Loop 1" to the bank'
click $BARS_MORE; check "+ makes two bars" expect_msg "Loop: 2 bars"
click $BANK_SAVE; check "a second save" expect_msg 'Saved "Loop 2" to the bank'; shot 01-two-saved
[ "${DRIVE_MODE:-}" = probe2 ] && { say "probe only"; exit 0; }
click $ARRANGE1; check "+ on Loop 1 lines it up" expect_msg '"Loop 1" is on the arrangement at bar 1'
click $ARRANGE2; check "+ on Loop 2 goes after it" expect_msg '"Loop 2" is on the arrangement at bar 2'
click $ARRANGE1; check "Loop 1 again after that" expect_msg '"Loop 1" is on the arrangement at bar 4'; shot 02-arranged


say "== play the arrangement, nudge and drag =="
click $VIEW_ARR; xdotool key space; sleep 2.0; shot 03-arrangement-playing; xdotool key space; sleep 0.3
check "nothing went wrong playing it" bash -c "! grep -q 'message: the arrangement is empty' '$log'"
click $CLIP3; shot 04-clip-selected
[ "${DRIVE_MODE:-}" = probe3 ] && { say "probe only"; exit 0; }
click $CLIP_RIGHT; check "▶ moves the clip a bar later" expect_msg "Clip 3 starts on bar 5"
drag $CLIP1 $DROP_BAR7; check "dragging clip 1 moves it" expect_msg "Clip 1 starts on bar 7"; shot 05-dragged
xdotool key ctrl+z; check "Ctrl+Z takes the drag back" expect_msg "Undid moving the clip"; shot 06-undone

say "== record with a saved loop clicked in =="
click $VIEW_LOOP; click $STOP
xdotool key ctrl+r; check "Ctrl+R arms recording" expect_msg "Recording starts"
xdotool key space; sleep 0.6
click $SAVED1; check "Loop 1 goes in from the next bar" expect_msg '"Loop 1" goes into the recording from bar 2'; shot 07-recording-in
xdotool key ctrl+r; check "Ctrl+R disarms" expect_msg "Record off"
sleep 5.5; xdotool key space; sleep 0.4
check "the trip with it became a pass" expect_msg "Recorded pass 1"; shot 08-pass-with-loop

say "== load and remove =="
click $SAVED1; check "a click loads Loop 1 onto the strip" expect_msg 'Loaded "Loop 1" onto the loop strip'; shot 09-loaded
click $DELETE2; check "× removes Loop 2 and its clip" expect_msg 'Removed "Loop 2" from the bank and 1 clip from the arrangement'; shot 10-removed
xdotool key ctrl+z; check "Ctrl+Z brings it back" expect_msg "Undid removing the saved loop"; shot 11-undone

say "== rename =="
click $RENAME1; check "✎ opens the name for typing" expect_msg "Type a loop name"; shot 12-renaming
xdotool key BackSpace BackSpace BackSpace BackSpace BackSpace BackSpace; xdotool key --delay 80 shift+g r o o v e; shot 13-typed
xdotool key Return; check "Enter renames the saved loop" expect_msg 'Renamed to "Groove"'; shot 14-renamed
xdotool key ctrl+z; check "Ctrl+Z takes the rename back" expect_msg "Undid renaming the saved loop"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
