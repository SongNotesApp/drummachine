#!/bin/bash
# Runs inside the virtual X server (called by run-app.sh with DRIVER=drive-files.sh). Shows the file buttons (New, Open, Save, Save as,
# Export), then answers the real file dialogs (the GTK portal in the private session) by typing paths: Save, Export, Save again,
# Save as, Save .songnotes and Open of that file on the starter project, checking what lands on disk; Open's dialog and the in-window
# ask over unsaved changes; and a start with a .songnotes path.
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
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=60000 "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm 2>/dev/null' EXIT
for _ in $(seq 100); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1.5
tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=' | tee -a "$report"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
shot 01-file-buttons
MORE="1119 216"
# The More menu beside the export format: Open folder and Save .songnotes.
xdotool mousemove $MORE click 1; sleep 0.8
shot 01-more-menu
mkdir -p "$out/proj"
# answer FILE: types FILE into the open dialog's name (or location) field and presses Enter.
answer() { sleep 0.5; xdotool key ctrl+a; xdotool type --delay 15 "$1"; sleep 0.3; xdotool key Return; sleep 2; }
xdotool mousemove 1066 279 click 1; sleep 2
answer "$out/proj/FromMenu"
check "More › Save .songnotes… asks where and writes the file" test -f "$out/proj/FromMenu.songnotes"
xdotool key ctrl+s; sleep 2
shot 02-save-dialog
answer "$out/proj/beat"
check "Save with no folder asks where, then writes the project there" test -f "$out/proj/beat/project.json"
xdotool key ctrl+e; sleep 2
answer "$out/proj/mix.wav"
check "Export asks where and writes the WAV there" sh -c "head -c 4 '$out/proj/mix.wav' | grep -q RIFF"
xdotool key ctrl+s; sleep 1
check "a later Save writes to the same folder without asking" grep -q "message: Saved to $out/proj/beat" "$log"
xdotool key ctrl+shift+s; sleep 2
answer "$out/proj/beat-copy"
check "Ctrl+Shift+S (Save as) asks for a new folder and saves there" test -f "$out/proj/beat-copy/project.json"
# A .songnotes copy for the phone, then Open (a file dialog) reads it back into a folder beside it.
xdotool key ctrl+shift+e; sleep 2
answer "$out/proj/Phone"
check "Ctrl+Shift+E (Save .songnotes) writes one zip file, adding the extension" sh -c "head -c 2 '$out/proj/Phone.songnotes' | grep -q PK"
xdotool key ctrl+o; sleep 2
shot 05-open-file-dialog
answer "$out/proj/Phone.songnotes"; sleep 1
check "Open on a .songnotes file opens it into a folder beside it" sh -c "grep -q 'message: Opened Phone.songnotes into $out/proj/Phone\$' '$log' && test -f '$out/proj/Phone/project.json'"
shot 06-opened-songnotes
windows() { xdotool search --onlyvisible --name '.*' 2>/dev/null | wc -l; }
w0=$(windows)
xdotool key ctrl+o; sleep 2
check "Ctrl+O with nothing unsaved opens the file dialog" [ "$(windows)" -gt "$w0" ]
shot 03-open-dialog
xdotool key Escape; sleep 1.5
check "cancelling the dialog closes it and leaves the app running" sh -c "[ \$(xdotool search --onlyvisible --name '.*' | wc -l) -eq $w0 ] && kill -0 $pid"
# Change the tempo (the BPM + button) so the project has unsaved changes; Ctrl+O then asks in the window first.
xdotool mousemove 531 216 click 1; sleep 0.5
xdotool key ctrl+o; sleep 1.5
check "with unsaved changes Ctrl+O asks in the window before any dialog" [ "$(windows)" -eq "$w0" ]
shot 04-open-confirm
xdotool mousemove 1142 351 click 1; sleep 2
check "the ask's Open button then opens the file dialog" [ "$(windows)" -gt "$w0" ]
shot 05-open-after-confirm
xdotool key Escape; sleep 1
# The file manager's way in: the program started with a .songnotes path (the desktop entry passes %f).
kill $pid 2>/dev/null; wait $pid 2>/dev/null
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/settings.json" DRUMMACHINE_EXIT_AFTER_MS=20000 "$bin" "$out/proj/Phone.songnotes" >"$out/cli.log" 2>&1 &
pid=$!
for _ in $(seq 100); do grep -q "window opened" "$out/cli.log" && break; sleep 0.2; done
check "started with a .songnotes path, it opens it into the next free folder" sh -c "grep -q 'opened $out/proj/Phone.songnotes into $out/proj/Phone 2' '$out/cli.log' && grep -q 'window opened' '$out/cli.log' && test -f '$out/proj/Phone 2/project.json'"
shot 07-started-with-file
grep "^message:" "$log" | tee -a "$report"
say "result: $([ $fail = 0 ] && echo PASS || echo FAIL)"
exit $fail
