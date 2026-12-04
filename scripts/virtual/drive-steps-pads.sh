#!/bin/bash
# Runs inside the virtual X server (called by run-app.sh with DRIVER=drive-steps-pads.sh). Clicks the Steps per bar buttons, adds and
# removes pads and undoes, checking the app's messages and taking screenshots. Coordinates are client-area pixels of the 1100x830 window.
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
eval "$(xdotool getwindowgeometry --shell "$win")"
say "window $win ${WIDTH}x${HEIGHT} at $X,$Y"
shot() { sleep 0.4; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.3; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
shot 01-start
[ "${PROBE:-0}" = 1 ] && { say "probe only"; exit 0; }
. "$(dirname "$0")/steps-pads-coords.sh"

say "== steps per bar =="
click $RES_32; check "1/32 gives 32 steps a bar" expect_msg "1/32: 32 steps a bar"; shot 02-thirty-two
click $STEP_32_LAST; shot 03-thirty-two-step
click $RES_8T; check "1/8T gives 12 steps a bar" expect_msg "1/8T: 12 steps a bar"; shot 04-eighth-triplets
click $RES_16; check "back to 1/16" expect_msg "1/16: 16 steps a bar"
xdotool key ctrl+z; check "Ctrl+Z undoes the steps change" expect_msg "Undid the steps per bar change"

say "== pads =="
click $ADD_EMPTY; check "+ Empty adds pad 9 with a key" expect_msg "Added pad 9 (9), key"; shot 05-nine-pads
key=$(grep -F "message: Added pad 9 (9), key" "$log" | tail -1 | sed 's/.*key //' | tr 'A-Z' 'a-z')
say "pad 9 plays: $key"
click $REMOVE_PAD2; check "the pad 2 remove button removes it" expect_msg "Removed pad 2"; shot 06-removed
click $UNDO; check "Undo brings pad 2 back" expect_msg "Undid removing the pad"; shot 07-undone
grep '^message:' "$log" | tee -a "$report" >/dev/null
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
say "settings file keys: $(tr -d '\n ' <"$out/settings.json" 2>/dev/null | head -c 400)"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
