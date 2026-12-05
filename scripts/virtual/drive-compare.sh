#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-compare.sh): t161u, the loop strip Compare. Saves the starter loop, regrids the strip to 1/8T, adds hits and saves that as Loop 2, then compares Loop 1 against the strip: ghost, own strip, back to off (nothing is placed). Coordinates are client pixels of the 1100x830 window.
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
click 981 303; check "Save loop" expect_msg 'Saved "Loop 1" to the bank'; shot 01-saved
click 668 605; sleep 0.4; shot 02-eighth-triplets
click 153 749; click 391 749; click 630 749; sleep 0.3
click 981 303; check "Save the regridded loop" expect_msg 'Saved "Loop 2" to the bank'
click 193 630; sleep 0.4; shot 04-compare-menu
click 212 692; sleep 0.3; shot 05-ghost
click 287 630; sleep 0.4; shot 06-own-strip
xdotool key ctrl+z; sleep 0.3; check "Compare is no undo step: Undo takes back the last real edit" expect_msg "Undid saving the loop"
check "nothing placed on the arrangement" bash -c "! grep \"^message:\" \"$log\" | grep -q arrangement"
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "no panic" bash -c "! grep -q panicked '$log'"
exit $fail
