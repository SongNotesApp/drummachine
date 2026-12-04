#!/bin/bash
# Runs inside the virtual X server (run-app.sh with DRIVER=drive-output.sh): the muted or changed output warning. Mutes the private
# null sink (wpctl, on the private PipeWire only), unmutes it, adds a second private null sink and makes it the default, and
# dismisses the warning. Each step is checked against the app's log ("output warning: ..."); screenshots go to OUT_DIR.
# DRIVE_MODE=probe stops after the first warning.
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
case "${XDG_RUNTIME_DIR:-}" in /tmp/dm-pw.*) ;; *) echo "refusing: not on the private PipeWire" >&2; exit 3;; esac
expect_log() { for _ in $(seq 40); do grep -qF "$1" "$log" && return 0; sleep 0.2; done; return 1; }
sink="Drum machine private null sink"
check "no warning while the output is fine" bash -c "sleep 3; ! grep -q 'output warning: The' '$log'"
wpctl set-mute @DEFAULT_AUDIO_SINK@ 1 2>/dev/null
check "a muted output is warned about" expect_log "output warning: The default output ($sink) is muted"; shot 01-muted
[ "${DRIVE_MODE:-}" = probe ] && { say "probe only"; exit 0; }
wpctl set-mute @DEFAULT_AUDIO_SINK@ 0 2>/dev/null
check "unmuting clears it" expect_log "output warning: none"
pw-cli create-node adapter '{ factory.name=support.null-audio-sink node.name=dm-null-2 node.description="Second private sink" media.class=Audio/Sink object.linger=true audio.position=[FL FR] }' >/dev/null 2>&1
sleep 1
id=$(wpctl status 2>/dev/null | grep "Second private sink" | grep -o '[0-9]\+\.' | head -1 | tr -d .)
say "second sink id: ${id:-none}"
wpctl set-default "$id" 2>/dev/null
check "a changed default output is warned about" expect_log "output warning: The default output changed from $sink to Second private sink"; shot 02-changed
DISMISS="941 15"   # the warning's Dismiss, at the right end of the title bar
click $DISMISS; shot 03-dismissed
check "Dismiss hides it" expect_log "output warning dismissed"
grep '^output warning' "$log" >>"$report"
kill $pid 2>/dev/null; wait $pid 2>/dev/null
check "the app ran to the end without a panic" bash -c "! grep -q panicked '$log'"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
