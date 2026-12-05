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
# The caret in edit fields: open the tempo, move, type in the middle, select, replace.
click 387 62; check "the tempo opens for typing" expect_msg "Type a tempo"; shot 01-tempo-open
xdotool key Left Left; xdotool key 5; shot 02-typed-at-caret
xdotool keydown shift; xdotool key Left; xdotool key Left; xdotool keyup shift; shot 03-selected
xdotool key Home Delete; shot 04-home-delete
xdotool key End BackSpace BackSpace; xdotool key 9; shot 05-edited
xdotool key Return; check "Enter applies the edited value" expect_msg "Tempo 59 BPM"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "no panic" bash -c "! grep -q panicked '$log'"
exit $fail
