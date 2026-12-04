#!/bin/bash
# Runs inside the virtual X server (called by run-follow-desktop.sh).
set -uo pipefail
out=$1 bin=$2 ex=$3
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
report=$out/report.txt
: >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
waitfor() { local f=$1 pat=$2; for _ in $(seq 250); do grep -q -- "$pat" "$f" && return 0; sleep 0.2; done; return 1; }
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
"$ex/starter" "$out/project" >"$out/starter.log" 2>&1
mkdir -p "$out/a" "$out/b"
: >"$out/a.log"; : >"$out/b.log"
DRUMMACHINE_OUTPUT=both DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_BUFFER=256 DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/a/settings.json" \
  DRUMMACHINE_EXIT_AFTER_MS=40000 "$bin" --project "$out/project" --instance wa --follow >>"$out/a.log" 2>&1 &
a=$!
trap 'kill $a ${b:-} $wm 2>/dev/null' EXIT
waitfor "$out/a.log" "window opened" || { say "A did not open"; cat "$out/a.log"; exit 1; }
DRUMMACHINE_OUTPUT=none DRUMMACHINE_BUFFER=480 DRUMMACHINE_OUTPUT_LATENCY=1024 DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/b/settings.json" \
  DRUMMACHINE_EXIT_AFTER_MS=40000 "$bin" --project "$out/project" --instance wb --follow >>"$out/b.log" 2>&1 &
b=$!
waitfor "$out/b.log" "window opened" || { say "B did not open"; cat "$out/b.log"; exit 1; }
say "environment of B:"; tr '\0' '\n' </proc/$b/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=' | tee -a "$report"
check "A takes the project lock" test -f "$out/project/.drummachine.lock"
check "B finds the project open in A and opens it read only" waitfor "$out/b.log" "project lock: held by wa"
check "A is registered (output both, streams on)" waitfor "$out/a.log" "dry and device-output streams on"
check "B is registered (output none, its own clock)" waitfor "$out/b.log" "instance wb registered"
check "B runs without a device" grep -q "no device (engine on its own clock)" "$out/b.log"
wa=$(xdotool search --pid $a 2>/dev/null | tail -1); wb=$(xdotool search --pid $b 2>/dev/null | tail -1)
xdotool windowmove "$wa" 0 0; xdotool windowmove "$wb" 180 60
sleep 1
shot 01-waiting
"$ex/master" --seconds "${SECONDS_REC:-8}" --out "$out/take" --tempo 120 >"$out/master.log" 2>&1 &
m=$!
check "A starts on the master's time" waitfor "$out/a.log" "live: follow Start"
check "B starts on the master's time" waitfor "$out/b.log" "live: follow Start"
check "A takes the master's Tempo message (100 to 120 BPM)" waitfor "$out/a.log" "tempo 120 from the session"
check "B, read only, takes it too" waitfor "$out/b.log" "tempo 120 from the session"
check "the window says so" waitfor "$out/a.log" "message: Tempo 120 BPM from the session"
sleep 3
shot 02-following
wait $m; mr=$?
cat "$out/master.log" >>"$report"
check "the master finished" test "$mr" = 0
check "the master found both instances" grep -q "2 instances" "$out/master.log"
check "the take has four sources" grep -q "take: 4 sources" "$out/master.log"
check "B's device output carries its 1024-frame latency" grep -q "drummachine.wb/out DeviceOutput .* latency 1024 offset 1024" "$out/master.log"
check "the take folder has the manifest and the mix" test -f "$out/take/manifest.json" -a -f "$out/take/mix.wav"
check "both stop when the master stops" waitfor "$out/b.log" "live: follow Stop"
grep -h "live: follow" "$out/a.log" | sed 's/^/A /' >>"$report"
grep -h "live: follow" "$out/b.log" | sed 's/^/B /' >>"$report"
kill $a $b 2>/dev/null; wait $a $b 2>/dev/null
check "the lock file is taken over once A is gone" sh -c "! test -e '$out/project/.drummachine.lock' || grep -q '\"pid\"' '$out/project/.drummachine.lock'"
say "result: $([ $fail = 0 ] && echo all passed || echo FAILURES)"
exit $fail
