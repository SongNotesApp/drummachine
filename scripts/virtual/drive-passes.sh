#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-passes.sh): R2a pass selection. Records two passes (a clap, then a
# tom), clicks pass 1 to select it, clicks a strip cell twice (it adds, then removes, a hit in the pass), undoes both, opens the pass menu and mutes it, selects pass 2, deselects, and
# removes a pass from its menu. Each step is checked against the app's messages; screenshots go to OUT_DIR. PROBE=1 stops after the
# recording (to read coordinates). Coordinates are client-area pixels of the 1100x830 window (passes-coords.sh).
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
say "environment of the app:"
tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PIPEWIRE_RUNTIME_DIR)=' | tee -a "$report"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { sleep 0.4; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click "${3:-1}"; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
count_msg() { grep -cF "message: $1" "$log"; }

say "== record two passes =="
xdotool key ctrl+r; check "Ctrl+R arms recording" expect_msg "Recording starts"
xdotool key space; sleep 0.6; xdotool key a   # pass 1: the loop and a clap (a loop is 2.4 s at 100 BPM)
sleep 2.6; xdotool key s                      # pass 2: pass 1 and a tom
sleep 1.0; xdotool key ctrl+r; check "Ctrl+R disarms" expect_msg "Record off"
sleep 3.5; xdotool key space; sleep 0.5
check "two passes are on the timeline" expect_msg "Recorded pass 2"
shot 01-two-passes
[ "${PROBE:-0}" = 1 ] && { grep '^message:' "$log" >>"$report"; say "probe only"; exit 0; }
. "$(dirname "$0")/passes-coords.sh"

say "== select, edit the pass, menu =="
click $PASS1; check "a click selects pass 1" expect_msg "Pass 1 selected: it plays alone"; shot 02-pass1-selected
click $STRIP_CELL; check "a click on the strip adds a hit to the pass" expect_msg "Pass 1: added a hit at step"
click $STRIP_CELL; check "a second click removes it again" expect_msg "Pass 1: removed the hit at step"; shot 02b-pass-edited
xdotool key ctrl+z; xdotool key ctrl+z; check "Ctrl+Z takes the edits back" expect_msg "Undid the pass edit"
xdotool key space; sleep 1.2; shot 03-pass1-playing; xdotool key space; sleep 0.3
click $PASS_MENU; shot 04-pass-menu
click $MENU_FIRST; check "the menu mutes the selected pass" expect_msg "Muted the pass"; shot 05-pass1-muted
click $PASS2; check "a click selects pass 2" expect_msg "Pass 2 selected"; shot 06-pass2-selected
click $PASS2; check "clicking it again deselects" expect_msg "No pass selected"
click $PASS2 3; check "a right click selects pass 2 and opens its menu" expect_msg "Pass 2 selected"; shot 07-right-click-menu
click $MENU_SECOND; check "the menu removes the pass" expect_msg "Removed the pass"; shot 08-removed
xdotool key ctrl+z; check "Ctrl+Z brings it back" expect_msg "Undid removing the pass"; shot 09-undone
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
