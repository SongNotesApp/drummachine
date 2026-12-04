#!/bin/bash
# Runs inside the virtual X server (called by run-app.sh). Drives the app with xdotool, listens on the private null sink, writes a log.
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log report=$out/report.txt
: >"$log"; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { # check DESCRIPTION CONDITION-COMMAND...
  local d=$1; shift
  if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi
}
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_BUFFER=${BUFFER:-256} DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=180000 "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1
say "audio line: $(grep '^audio:' "$log")"
say "environment of the app:"
tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PIPEWIRE_RUNTIME_DIR)=' | tee -a "$report"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
eval "$(xdotool getwindowgeometry --shell "$win")"; W=$WIDTH H=$HEIGHT
say "window $win ${W}x${H} at $X,$Y"
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
shot 01-start
. "$(dirname "$0")/app-coords.sh"
xyclick() { xdotool mousemove --window "$win" $1 $2; sleep 0.2; xdotool click 1; sleep 0.3; }

# peak SECONDS COMMAND...: records the null sink for SECONDS while COMMAND runs, prints the peak of the 16-bit samples (0 to 32768).
peak() {
  local secs=$1; shift
  rm -f "$out/cap.raw"
  pw-record --target dm-null-sink -P stream.capture.sink=true --rate 48000 --channels 2 --format s16 "$out/cap.raw" 2>>"$out/capture.log" &
  local rec=$!
  sleep 0.6
  "$@"
  sleep "$secs"
  kill $rec 2>/dev/null; wait $rec 2>/dev/null
  od -An -v -t d2 -w2 "$out/cap.raw" | awk 'BEGIN{m=0} {v=$1<0?-$1:$1; if(v>m)m=v} END{print m}'
}
louder() { [ "$1" -gt "$2" ]; }
silent() { [ "$1" -eq 0 ]; }
nothing() { :; }

say "== sound =="
p=$(peak 1 nothing); say "silence before any press: peak $p"; check "silent before a press" silent "$p"
p=$(peak 1 xdotool key z); say "tap z: peak $p"; check "a hot key sounds" louder "$p" 200
p=$(peak 1 xdotool key ctrl+z); say "ctrl+z: peak $p"; check "a shortcut does not play the pad" silent "$p"

click_pad() { xdotool mousemove --window "$win" $PAD1; sleep 0.2; xdotool click 1; }
p=$(peak 1 click_pad); say "mouse click on pad 1 at $PAD1: peak $p"; check "a mouse click sounds" louder "$p" 200
p=$(peak 2 xdotool key space); say "space (play): peak $p"; check "play starts the loop" louder "$p" 200
shot 02-playing
xdotool key space; sleep 1.5
p=$(peak 1 nothing); say "after pause and ringing done: peak $p"; check "pause stops the loop" silent "$p"
hold_gate() { xdotool keydown v; sleep 0.4; xdotool keyup v; }
p=$(peak 1.5 hold_gate); say "hold the gate pad v 0.4 s: peak $p"; check "a gate pad sounds" louder "$p" 200
p=$(peak 1 nothing); say "after release: peak $p"; check "a gate pad is silent after release" silent "$p"
chord() { xdotool keydown z keydown x keydown c; sleep 0.3; shot 03-chord; xdotool keyup z keyup x keyup c; }
p=$(peak 1 chord); say "chord z x c: peak $p"; check "a chord sounds" louder "$p" 200
focus_loss() { xdotool keydown v; sleep 0.3; xdotool key ctrl; sleep 0.2; xdotool keyup v; }
p=$(peak 0.2 focus_loss); p=$(peak 1.5 nothing); say "gate released by a modifier change, then silence: peak $p"; check "a modifier change releases the held gate pad" silent "$p"

say "== latency: ${TAPS:-30} taps of z, 150 ms apart =="
for i in $(seq "${TAPS:-30}"); do xdotool key z; sleep 0.15; done
sleep 0.5
lines=$(grep -c '^press-to-block' "$log")
say "press-to-block samples: $lines"
# a press is measured only when the window polls within 1.5 blocks of the block that applied it, so a share of them is
check "presses were measured" test "$lines" -ge 3
grep '^press-to-block' "$log" | sed 's/.*ms=//' | sort -n | awk '{a[NR]=$1} END{p=int(NR*0.9); if(p<1)p=1; if(NR){printf "## press-to-block ms: n=%d min=%s median=%s p90=%s max=%s\n",NR,a[1],a[int((NR+1)/2)],a[p],a[NR]}}' | tee -a "$report"
say "buffer: ${BUFFER:-256} frames at 48000 Hz = $(awk -v b="${BUFFER:-256}" 'BEGIN{printf "%.2f", b/48}') ms per block"

say "== recording and editing =="
expect_msg() { for _ in $(seq 40); do grep -q "^message: $1" "$log" && return 0; sleep 0.2; done; return 1; }
xdotool key ctrl+r; check "Ctrl+R arms recording" expect_msg "Recording starts"
xdotool key space; sleep 0.5; xdotool key a; sleep 0.3; xdotool key s
for _ in $(seq 40); do grep -q "^message: Recorded pass 1" "$log" && break; sleep 0.2; done
check "a pass is recorded after one trip of the loop" grep -q "^message: Recorded pass 1" "$log"
shot 05-recorded
xdotool key ctrl+r; check "Ctrl+R disarms" expect_msg "Record off"
xdotool key space; sleep 0.4
undo() { xyclick $UNDO; }
undo; check "Undo takes the recorded pass back" expect_msg "Undid the recorded pass"
undo; check "Undo with nothing left says so" expect_msg "Nothing to undo"
xdotool key Up; sleep 0.3; shot 06-tempo
learn() { xyclick $KEY1; }
learn; check "clicking a Key chip starts learning" expect_msg "Press the key for pad 1"
shot 07-learning
xdotool key m; check "pressing a free key rebinds the pad" expect_msg "Pad 1 plays M"
p=$(peak 1 xdotool key m); plain=$p; say "tap m: peak $p"; check "the new key plays pad 1" louder "$p" 200
p=$(peak 1 xdotool key z); say "tap z: peak $p"; check "the old key no longer plays pad 1 sound" silent "$p"
learn; xdotool key x; check "a taken key reports the conflict" expect_msg "X already plays pad 2"
xdotool key Escape; check "Escape cancels learning" expect_msg "Rebinding cancelled"
shot 08-rebound
saved=$(grep -c '"m"' "$out/settings.json" 2>/dev/null); say "settings file mentions the new key: $saved"; check "the rebinding was saved" test "${saved:-0}" -ge 1

say "== follow tempo =="
follow() { xyclick $FOLLOW1; }
follow; check "the Follow tempo button turns it on" expect_msg "Pad 1 follows the tempo from"
shot 10-follow-on
xdotool key --delay 40 Down Down Down Down Down Down Down Down Down Down; sleep 0.3
# the stretch runs in the background and is often done before the window logs it pending; it must end at 0 if it was seen
for _ in $(seq 100); do last=$(grep '^stretch pending=' "$log" | tail -1); [ -z "$last" ] || [ "$last" = "stretch pending=0" ] && break; sleep 0.2; done
say "stretch lines: $(grep -c '^stretch pending=' "$log")"
check "no stretch is left pending" sh -c "[ -z \"\$(grep '^stretch pending=' '$log' | tail -1)\" ] || [ \"\$(grep '^stretch pending=' '$log' | tail -1)\" = 'stretch pending=0' ]"
sleep 1
p=$(peak 1 xdotool key m); say "tap m (pad 1, stretched kick at 91 BPM): peak $p (unstretched $plain)"; check "a stretched sound plays" louder "$p" 200
check "and it is the stretched sound, not the original" test "$p" -ne "$plain"
shot 11-follow-stretched
follow; check "turning it off again" expect_msg "Pad 1 keeps its own length"

say "== typed tempo =="
bpm_field() { xyclick $BPM_FIELD; }
bpm_clear() { xdotool key --delay 40 BackSpace BackSpace BackSpace BackSpace; }
bpm_field; check "clicking the tempo opens the field" expect_msg "Type a tempo"
shot 18-bpm-editing
p=$(peak 1 xdotool key m); say "pad key m while typing a tempo: peak $p"; check "a pad key is silent while the tempo is typed (nothing was held)" silent "$p"
bpm_clear; xdotool key --delay 40 1 2 0; sleep 0.3
shot 19-bpm-typed
xdotool key Return; check "Enter applies the typed tempo" expect_msg "Tempo 120 BPM"
p=$(peak 1 xdotool key m); say "tap m after Enter: peak $p"; check "pads play again after Enter" louder "$p" 200
bpm_field; xdotool key --delay 40 5; xdotool key Escape; check "Escape cancels" expect_msg "Tempo unchanged"
p=$(peak 1 xdotool key m); say "tap m after Escape: peak $p"; check "pads play again after Escape" louder "$p" 200
bpm_field; bpm_clear; xdotool key --delay 40 9 9 9 Return; check "a tempo above the range is limited" expect_msg "Tempo limited to 400"
shot 20-bpm-limited
bpm_field; bpm_clear; xdotool key --delay 40 9 1 Return; check "and 91 puts it back" expect_msg "Tempo 91 BPM"
bpm_field; xyclick $AWAY
p=$(peak 1 xdotool key m); say "tap m after clicking away: peak $p"; check "clicking elsewhere closes the field and pads play" louder "$p" 200

say "== loop strip resize =="
shot 14-strip-default
strip_h() { sed -n 's/.*"loop_strip_height": *\([0-9.]*\).*/\1/p' "$out/settings.json" 2>/dev/null | head -1; }
check "no height is saved until the user drags" test -z "$(strip_h)"
HY=${HANDLE_Y:-$GRIP_Y}; HX=$GRIP_X
drag_strip() { xdotool mousemove --window "$win" $HX "$1"; sleep 0.2; xdotool mousedown 1; sleep 0.2
  xdotool mousemove_relative --sync 0 $(( $2 / 2 )); sleep 0.1; xdotool mousemove_relative --sync 0 $(( $2 - $2 / 2 )); sleep 0.2; xdotool mouseup 1; sleep 0.5; }
drag_strip $HY -70
shot 15-strip-short
h1=$(strip_h); say "height after dragging up 70 px: ${h1:-none}"
check "dragging the bottom edge up shrinks the rows and saves the height" test -n "$h1" -a "${h1%.*}" -lt 100 -a "${h1%.*}" -gt 30
drag_strip $((HY - 70)) 60
shot 16-strip-tall
h2=$(strip_h); say "height after dragging down 60 px: ${h2:-none}"
check "dragging it down grows the rows" test -n "$h2" -a "${h2%.*}" -gt "${h1%.*}"
xdotool mousemove --window "$win" $HX $((HY - 10)); sleep 0.2; xdotool click --repeat 2 --delay 80 1; sleep 0.5
check "a double click on the grip shows every pad row again" expect_msg "Loop strip height reset"
check "and the saved height is gone" test -z "$(strip_h)"
shot 17-strip-reset

say "== file dialog (portal) =="
before=$(xdotool search --onlyvisible --name '.' 2>/dev/null | wc -l)
xyclick $EXPORT; sleep 3.7
after=$(xdotool search --onlyvisible --name '.' 2>/dev/null | wc -l)
shot 09-dialog
say "visible windows before/after clicking Export WAV: $before/$after"
if [ "$after" -gt "$before" ]; then say "INFO the save dialog opened in the virtual display"; else say "INFO no dialog window appeared (portal dialogs are not testable here; verified by hand only)"; fi
xdotool key ctrl+a; xdotool type --delay 20 "$out/export-mix.wav"; xdotool key Return
check "the export dialog writes the mix" expect_msg "Exported"
sleep 0.5
wav=$out/export-mix.wav; say "exported file: $(stat -c %s "$wav" 2>/dev/null || echo missing) bytes, header $(head -c 4 "$wav" 2>/dev/null)"
check "the exported file is a WAV" test "$(head -c 4 "$wav" 2>/dev/null)" = RIFF

say "== other export formats (ffmpeg) =="
# the format list: open it, then pick the line for $1 (WAV, FLAC, MP3, Opus top to bottom, FORMAT_STEP px apart)
fmt() { xyclick $FORMAT; shot 13-format-list; local n; case $1 in WAV) n=1;; FLAC) n=2;; MP3) n=3;; Opus) n=4;; esac
  set -- $FORMAT; xyclick $1 $(( $2 + ${FORMAT_STEP:-26} * n )); }
fmt FLAC; check "the format list picks FLAC" expect_msg "Exports are FLAC files"
shot 13-format-flac
fmt WAV; check "and WAV again" expect_msg "Exports are WAV files"
for ext in flac mp3 opus; do
  case $ext in flac) fmt FLAC;; mp3) fmt MP3;; opus) fmt Opus;; esac
  xyclick $EXPORT; sleep 2.7
  xdotool key ctrl+a; xdotool type --delay 20 "$out/export-mix.$ext"; xdotool key Return
  check "the export dialog writes $ext" expect_msg "Exported $out/export-mix.$ext"
  sleep 0.5
  say "$ext: $(stat -c %s "$out/export-mix.$ext" 2>/dev/null || echo missing) bytes"
done
check "the FLAC file starts with fLaC" test "$(head -c 4 "$out/export-mix.flac" 2>/dev/null)" = fLaC
check "the MP3 file is an MP3 stream" sh -c "head -c 3 '$out/export-mix.mp3' | grep -q ID3 || [ \"\$(head -c 2 '$out/export-mix.mp3' | od -An -tx1 | tr -d ' ')\" = fffb ]"
check "the Opus file is an Ogg stream" test "$(head -c 4 "$out/export-mix.opus" 2>/dev/null)" = OggS
if command -v ffprobe >/dev/null; then
  say "flac: $(ffprobe -v error -show_entries stream=codec_name,sample_rate,channels,bits_per_raw_sample,duration -of csv=p=0 "$out/export-mix.flac")"
  say "mp3: $(ffprobe -v error -show_entries stream=codec_name,sample_rate,channels,duration -of csv=p=0 "$out/export-mix.mp3")"
  say "opus: $(ffprobe -v error -show_entries stream=codec_name,sample_rate,channels,duration -of csv=p=0 "$out/export-mix.opus")"
fi
shot 12-exported

say "== window =="
xdotool mousemove --window "$win" 100 16; sleep 0.2; xdotool click --repeat 2 --delay 80 1; sleep 0.8
eval "$(xdotool getwindowgeometry --shell "$win")"; say "after a double click on the bar: ${WIDTH}x${HEIGHT} (was ${W}x${H})"
check "a double click on the bar maximizes" test "$WIDTH" -gt "$W"
shot 04-maximized
xdotool mousemove --window "$win" 100 16; sleep 0.2; xdotool click --repeat 2 --delay 80 1; sleep 0.8
xdotool mousemove --window "$win" $((W - 20)) 16; sleep 0.2; xdotool click 1; sleep 1
if kill -0 $pid 2>/dev/null; then say "close button: process still running"; fail=1; else say "close button: process exited"; fi
say "panics or audio errors in the app log: $(grep -v MESA "$log" | grep -ci -E "panic|audio error|error:")"
[ "$fail" = 0 ] && say "ALL PASSED" || say "SOME FAILED"
exit $fail
