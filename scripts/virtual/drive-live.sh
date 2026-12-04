#!/bin/bash
# Runs inside the virtual X server (called by run-live.sh). Two instances on loopback: A hosts (--share), B joins with the link,
# A lets B in, B follows A's project read-only, A's edit reaches B, B's edit is refused, A quits and B becomes host.
set -uo pipefail
out=$1 bin=$2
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
mkdir -p "$out/a" "$out/b"
: >"$out/a.log"; : >"$out/b.log"
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/a/settings.json" DRUMMACHINE_EXIT_AFTER_MS=${A_EXIT_MS:-50000} \
  "$bin" --share >>"$out/a.log" 2>&1 &
a=$!
trap 'kill $a ${b:-} $wm 2>/dev/null' EXIT
waitfor "$out/a.log" "window opened" || { say "A did not open"; cat "$out/a.log"; exit 1; }
link=$(grep -m1 '^live link: ' "$out/a.log" | sed 's/^live link: //')
check "A hosts and prints a link" test -n "$link"
say "link scheme: ${link%%://*}"
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/b/settings.json" DRUMMACHINE_EXIT_AFTER_MS=90000 \
  "$bin" --join "$link" >>"$out/b.log" 2>&1 &
b=$!
waitfor "$out/b.log" "window opened" || { say "B did not open"; cat "$out/b.log"; exit 1; }
say "environment of A:"; tr '\0' '\n' </proc/$a/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=' | tee -a "$report"
check "B waits for the host" waitfor "$out/b.log" "message: Waiting for the host"
wa=$(xdotool search --pid $a 2>/dev/null | tail -1); wb=$(xdotool search --pid $b 2>/dev/null | tail -1)
xdotool windowmove "$wa" 0 0; xdotool windowmove "$wb" 180 60
click() { xdotool windowactivate --sync "$1" 2>/dev/null; xdotool windowraise "$1"; sleep 0.3; xdotool mousemove --window "$1" "$2" "$3"; sleep 0.2; xdotool click 1; sleep 0.3; }
sleep 1.5
shot 01-waiting
click "$wa" "${LETIN_X:-40}" "${LIVE_Y:-140}"
check "A lets B in" waitfor "$out/a.log" "live: let in 1"
check "B follows A's project with its sounds" waitfor "$out/b.log" "live: following; [1-9]"
shot 02-following
# A changes the tempo; B gets it
click "$wa" "${BPMP_X:-441}" "${BPM_Y:-65}"
check "A publishes the change" waitfor "$out/a.log" "live: published rev"
sleep 1.5
n=$(grep -c "live: following;" "$out/b.log")
check "B follows the change ($n project updates)" test "$n" -ge 2
# B tries to edit
xdotool windowactivate --sync "$wb"; sleep 0.3; xdotool key ctrl+r; sleep 0.5
click "$wb" "${BPMP_X:-441}" "${BPM_Y:-65}"
check "B's edit is refused as read only" waitfor "$out/b.log" "message: Read only"
shot 03-read-only
# listen-along: A streams its master out and plays; B listens
click "$wa" "${STREAM_X:-40}" "${LIVE_Y:-140}"
check "A streams its master out" waitfor "$out/a.log" "live: stream on 48000 Hz 2 ch"
xdotool windowactivate --sync "$wa"; sleep 0.2; xdotool key space
click "$wb" "${STREAM_X:-40}" "${LIVE_Y:-140}"
check "B listens" waitfor "$out/b.log" "live: listen on"
sleep 7
shot 035-listening
check "B receives the stream" waitfor "$out/b.log" "live: listen frames=[1-9]"
check "A sees one listener" waitfor "$out/a.log" "live: stream listeners=1"
say "listen-along, last measurement (two processes, loopback, direct): $(grep 'live: listen frames' "$out/b.log" | tail -1 | sed 's/^live: listen //')"
say "host side: $(grep 'live: stream listeners' "$out/a.log" | tail -1 | sed 's/^live: //')"
last=$(grep 'live: listen frames' "$out/b.log" | tail -1)
check "no frames missed" grep -q "missed=0 " <<<"$last"
xdotool windowactivate --sync "$wa"; sleep 0.2; xdotool key space
# A quits; the session goes to B
check "A leaves on exit" waitfor "$out/a.log" "^exit"
check "B becomes host" waitfor "$out/b.log" "live: BecameHost"
check "B says it hosts now" waitfor "$out/b.log" "message: You host the session now"
sleep 1; shot 04-b-hosts
say "A's live lines:"; grep '^live:' "$out/a.log" | sed 's/link .*/link (elided)/' | tee -a "$report"
say "B's live lines:"; grep '^live:' "$out/b.log" | tee -a "$report"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
