#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-backing.sh): loading a WAV as the backing track shows its waveform and
# controls on the arrangement panel, finds its tempo, and its volume, mute, start nudge and export choice can be changed. Needs ffmpeg
# (for the demo WAV, a synthetic 128 BPM groove of 12 bars). DRIVE_MODE=probe stops after the first screenshot.
# Coordinates are client-area pixels of the 1100x830 window (backing-coords.sh).
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
wav="$out/Jam 128.wav" wav2="$out/Jam 140.wav"
# a kick on every beat, a snare on 2 and 4, hats on the offbeats, a bass note that changes every bar; $1 is the BPM
groove() { local b bar h q; read -r b bar h q < <(awk -v t="$1" 'BEGIN { b = 60 / t; printf "%.9f %.9f %.9f %.9f\n", b, 4 * b, 2 * b, b / 2 }')
  ffmpeg -y -v error -f lavfi -i "aevalsrc='0.8*exp(-14*mod(t,$b))*sin(2*PI*(50+90*exp(-30*mod(t,$b)))*mod(t,$b))+0.25*(random(0)*2-1)*exp(-40*mod(t+$b,$h))+0.12*(random(1)*2-1)*exp(-90*mod(t+$q,$b))+0.25*sin(2*PI*(55+11*floor(mod(t/$bar,4)))*t)*exp(-2*mod(t,$h))':s=44100:d=22.5" -ac 1 "$2"; }
groove 128 "$wav" && groove 140 "$wav2" || { say "no demo WAV (ffmpeg)"; exit 1; }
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
# The tempo notice and the backing panel add about 80 px on top (the content runs past 980): give the window room for its natural layout (backing-coords.sh),
# otherwise the pads and the loop strip give up height and scroll, and the buttons below move up.
xdotool windowsize "$win" 1100 1100; sleep 1.5
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { xdotool mousemove --window "$win" 600 5; sleep 0.3; xdotool mousemove --window "$win" 610 8; sleep 1.2; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
expect_more() { for _ in $(seq 25); do [ "$(grep -cF "message: $1" "$log")" -gt "$2" ] && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/backing-coords.sh"
click $LANE_ARRANGEMENT
shot 01-start
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }

click $BACKING_ADD; sleep 3.7
shot 02-dialog
xdotool key ctrl+a; xdotool type --delay 20 "$wav"; xdotool key Return
check "the track loads and shows the arrangement" expect_msg "Backing track Jam 128 loaded"
if grep -qF "message: Backing track Jam 128 loaded. Jam 128.wav may be" "$log"; then say "tempo only offered (unsure): using it"; click $NOTICE_USE; fi
check "its tempo is set" expect_msg "Backing track Jam 128 loaded. Tempo set to 128 BPM from Jam 128.wav"
shot 03-loaded
[ "${DRIVE_MODE:-}" = loaded ] && { say "loaded only"; exit 0; }
click $BACKING_VOLUME
xdotool key BackSpace BackSpace BackSpace BackSpace; xdotool type --delay 40 "60"; xdotool key Return
check "the volume can be typed" expect_msg "Backing track volume 60%"
click $BACKING_MUTE
check "mute works" expect_msg "Backing track muted"
shot 04-muted
click $BACKING_MUTE
check "and unmutes" expect_msg "Backing track on"
click $BACKING_START
xdotool key BackSpace BackSpace BackSpace BackSpace BackSpace BackSpace; xdotool key minus; xdotool type --delay 40 "20"; xdotool key Return
check "the start can be typed, minus allowed" expect_msg "Backing track starts 20 ms early"
click $BACKING_EARLIER
check "the nudge button moves it by 10 ms" expect_msg "Backing track starts 30 ms early"
click $BACKING_EXPORT
check "exports can include it" expect_msg "Exports of the arrangement and the song include the backing track"
click $BACKING_EXPORT
check "and leave it out again" expect_msg "Exports leave the backing track out"
click $NOTICE_CLOSE
click $BACKING_DETECT_UP
check "Detect BPM finds the tempo again after the notice was closed" expect_msg "Jam 128.wav is 128 BPM, the tempo already"
click $BACKING_REPLACE; sleep 3.7
xdotool key ctrl+a; xdotool type --delay 20 "$wav2"; xdotool key Return
check "Replace looks for the new track's tempo" bash -c "for _ in \$(seq 25); do grep -qE 'message: Backing track Jam 140 loaded\. .*140 BPM' '$log' && exit 0; sleep 0.2; done; exit 1"
shot 08-replaced
click $PAD1_BPM
check "a pad's BPM button asks too (the kick is too short)" expect_msg "Kick is too short to find a tempo in"
xdotool key space; sleep 2.5
shot 05-playing
xdotool key space
click $WAVE_MID; sleep 0.5; shot 06-seek
xdotool key ctrl+z; xdotool key ctrl+z
click $BACKING_REMOVE
check "remove takes it out" expect_msg "Backing track removed (Undo brings it back)"
shot 07-removed
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ]
