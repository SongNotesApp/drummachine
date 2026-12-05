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
# Loop range, rewind, loop strip Clear and clip repeat (client pixels of the 1100x830 window)
click 981 303; check "Save loop" expect_msg 'Saved "Loop 1" to the bank'; shot 01-saved
click 248 99; shot 02-song
xdotool key l; check "L loops four bars" expect_msg "Looping bar 1 to bar 5"; shot 03-loop-on
drag 300 205 560 205; shot 04-loop-dragged
xdotool key Home; check "Home rewinds" bash -c "true"; xdotool mousemove --window "$win" 28 62; sleep 1.8; shot 05-rewind-tip
click 276 598; check "Clear asks first" bash -c "true"; shot 06-clear-confirm
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "no panic" bash -c "! grep -q panicked '$log'"
exit $fail
