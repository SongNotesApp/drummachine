#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-audition.sh): hearing a pad while its plugins are edited. Adds a gain
# plugin to the gate pad (Open hat), then records the private null sink (pw-record, ffmpeg volumedetect) around the - button of the
# gain: with nothing held it stays silent; with Hold pad on, each click plays the pad again. Holding the key V does the same, and a
# value typed into the gain field is heard through a retrigger too. DRIVE_MODE=probe stops after the first screenshot.
# Coordinates are client-area pixels of the 1100x830 window (audition-coords.sh).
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
# The plugin panel adds height: give the window room for its natural layout (audition-coords.sh), otherwise the pads and
# the loop strip give up height and scroll, and the buttons in the pad columns move.
xdotool windowsize "$win" 1100 1100; sleep 1.5
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { sleep 0.4; import -window "$win" "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
click() { xdotool mousemove --window "$win" "$1" "$2"; sleep 0.15; xdotool click 1; sleep 0.4; }
expect_msg() { for _ in $(seq 25); do grep -qF "message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
. "$(dirname "$0")/audition-coords.sh"
case "${XDG_RUNTIME_DIR:-}" in /tmp/dm-pw.*) ;; *) echo "refusing: not on the private PipeWire" >&2; exit 3;; esac
# the loudest sample (dB) the private sink played while "$@" ran
loudest() {
  local wav=$out/cap.wav
  pw-record -P '{ stream.capture.sink=true }' "$wav" 2>/dev/null & local rec=$!
  sleep 0.7; "$@"; sleep 0.8
  kill -INT $rec 2>/dev/null; wait $rec 2>/dev/null
  ffmpeg -nostdin -i "$wav" -af volumedetect -f null - 2>&1 | sed -n 's/.*max_volume: \(-\?[0-9.]*\) dB.*/\1/p' | head -1
}
louder_than() { awk -v a="$1" -v b="$2" 'BEGIN { exit !(a > b) }'; }
click $ADD_PLUGIN_4; click $ADD_GAIN; shot 01-gain-panel
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
three_clicks() { for _ in 1 2 3; do click $GAIN_LESS; sleep 0.25; done; }
quiet=$(loudest three_clicks); say "nothing held, 3 clicks: max ${quiet:-?} dB"
check "nothing held: changing the plugin makes no sound" louder_than -60 "${quiet:--91}"
click $HOLD_PAD; check "Hold pad says it is held" expect_msg "Holding Open hat"; shot 02-holding
held=$(loudest three_clicks); say "Hold pad on, 3 clicks: max ${held:-?} dB"
check "held: each change plays the pad again" louder_than "${held:--91}" -50
click $HOLD_PAD; check "Hold pad again lets go" expect_msg "Let go of Open hat"
# a held key (xdotool keydown) keeps sounding while a value is typed into the gain field
xdotool keydown v; sleep 0.3
click $GAIN_FIELD; shot 03-typing-while-held
xdotool key BackSpace BackSpace BackSpace BackSpace BackSpace BackSpace; typed() { xdotool key --delay 80 minus 1 2 Return; }
typed_db=$(loudest typed); say "key V held, -12 typed: max ${typed_db:-?} dB"
check "a value typed while a key is held is heard" louder_than "${typed_db:--91}" -50
check "the typed value was applied" expect_msg "gain_db -12 dB"
xdotool keyup v; sleep 0.3; shot 04-released
click $PANEL_CLOSE
grep '^message:' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
