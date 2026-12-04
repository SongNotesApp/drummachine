#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-tempo.sh): importing a WAV with a beat sets the tempo and shows a notice
# with the value to edit, a button back to the old tempo and a close button. Needs ffmpeg (for the demo WAV, a synthetic 124 BPM beat).
# DRIVE_MODE=probe stops after the first screenshot. Coordinates are client-area pixels of the 1100x830 window (tempo-coords.sh).
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
wav="$out/Funk break 124.wav"
ffmpeg -y -v error -f lavfi -i "aevalsrc='0.8*exp(-14*mod(t,0.483871))*sin(2*PI*(50+90*exp(-30*mod(t,0.483871)))*mod(t,0.483871))+0.25*(random(0)*2-1)*exp(-70*mod(t+0.241935,0.483871))+0.3*(random(1)*2-1)*exp(-30*mod(t+0.725806,0.967742))':s=44100:d=10" -ac 1 "$wav" || { say "no demo WAV (ffmpeg)"; exit 1; }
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
shot() { sleep 0.8; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
expect_more() { for _ in $(seq 25); do [ "$(grep -cF "message: $1" "$log")" -gt "$2" ] && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/tempo-coords.sh"
shot 01-start
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }

click $ADD_PAD_WAV; sleep 3.7
shot 02-dialog
xdotool key ctrl+a; xdotool type --delay 20 "$wav"; xdotool key Return
check "the import sets the tempo from the WAV" expect_msg "Tempo set to 124 BPM from Funk break 124.wav"
shot 03-notice
click $NOTICE_FIELD
xdotool key BackSpace BackSpace BackSpace BackSpace BackSpace BackSpace
xdotool type --delay 40 "123.5"
shot 04-editing
xdotool key Return
check "typing over the notice's value sets the tempo" expect_msg "Tempo set to 123.5 BPM from Funk break 124.wav"
shot 05-edited
click $NOTICE_BACK
check "the back button restores the old tempo" expect_msg "Tempo back to 100 BPM"
shot 06-reverted
seen=$(grep -cF "message: Tempo set to 123.5 BPM" "$log")
click $NOTICE_USE
check "Use applies the found tempo again" expect_more "Tempo set to 123.5 BPM from Funk break 124.wav" "$seen"
xdotool key ctrl+z; check "Ctrl+Z takes the tempo back" expect_msg "Undid the tempo taken from the WAV"
click $NOTICE_CLOSE; shot 07-closed
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ]
