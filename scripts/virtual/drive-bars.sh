#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-bars.sh): growing Bars copies the last bar, and the clone button over
# a bar puts a copy on the end (with a tooltip, undoable), the bar numbers pick a section that moves, saves to the bank and deletes, a drag
# over the header picks steps that save as a shorter loop, and 1/64 gives 64 steps a bar. DRIVE_MODE=probe stops after the first screenshot.
# Coordinates are client-area pixels of the 1100x830 window (bars-coords.sh).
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
away() { xdotool mousemove --window "$win" 900 120; sleep 0.3; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/bars-coords.sh"
click $BARS_MORE; check "+ makes two bars" expect_msg "Loop: 2 bars"
shot 01-two-bars
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
click $CLAP_BAR2_STEP2; shot 02-clap-bar2
click $BARS_MORE; check "+ again makes three bars" expect_msg "Loop: 3 bars"; shot 03-three-bars-copies-bar2
xdotool mousemove --window "$win" $CLONE_BAR1; sleep 1.6; shot 04-clone-tooltip
xdotool click 1; check "the clone button puts a copy of bar 1 on the end" expect_msg "Cloned bar 1 to the end as bar 4 (the loop is 4 bars)"; shot 05-cloned
xdotool key ctrl+z; check "Ctrl+Z takes the clone back" expect_msg "Undid cloning the bar"; shot 06-undone
click $PICK_BAR2; check "bar 2's number picks it" expect_msg "Bar 2 picked"
xdotool keydown shift; click $PICK_BAR3_PICKED; xdotool keyup shift
check "Shift+click stretches the section to bar 3" expect_msg "Bars 2–3 picked"; away; shot 07-section-picked
click $SECTION_EARLIER; check "Earlier moves the section to bars 1-2" expect_msg "Moved bars 2–3 to bars 1–2"; away; shot 08-section-moved
click $SECTION_SAVE; check "Save to bank saves the bars" expect_msg "Saved bars 1–2 to the bank as \"Bars 1–2\""; away; shot 09-section-saved
click $SECTION_DELETE; check "Delete takes the bars out" expect_msg "Deleted bars 1–2 (the loop is 1 bar)"; away; shot 10-section-deleted
xdotool key ctrl+z; check "Ctrl+Z brings them back" expect_msg "Undid deleting the bars"; shot 11-delete-undone
drag() { xdotool mousemove --window "$win" $1 $2; sleep 0.15; xdotool mousedown 1; sleep 0.2; xdotool mousemove --window "$win" $3 $4; sleep 0.3; xdotool mousemove --window "$win" $5 $6; sleep 0.3; xdotool mouseup 1; sleep 0.4; }
drag $BEAT_BAR2_2 $BEAT_BAR2_2_NUDGE $BEAT_BAR2_3; check "a drag over the header picks bar 2 beats 2-3 (its steps 5-12)" expect_msg "Bar 2 beats 2–3 (2 beats) picked"; away; shot 12-beats-picked
click $BEATS_SAVE; check "Save to bank saves the steps as a shorter loop" expect_msg "Saved bar 2 beats 2–3 (2 beats) to the bank as \"Bar 2 beats 2–3\""; away; shot 13-beats-saved
click $BEATS_CLEAR; click $RES_64; check "1/64 gives 64 steps a bar" expect_msg "1/64: 64 steps a bar"; away; shot 14-sixty-fourths
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
