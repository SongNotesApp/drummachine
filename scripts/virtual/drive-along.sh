#!/bin/bash
# Runs inside the virtual X server (called by run-along.sh). Record-along between two instances on loopback: A hosts and B joins,
# both play the loop, A streams its dry voices and shares its last loop as a take, B plays A's take on its own loop (exact), then
# A's live playing a whole bar later. Writes the measurements.
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
report=$out/report.txt
: >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
waitfor() { local f=$1 pat=$2; for _ in $(seq 100); do grep -q -- "$pat" "$f" && return 0; sleep 0.2; done; return 1; }
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
mkdir -p "$out/a" "$out/b"; : >"$out/a.log"; : >"$out/b.log"
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/a/settings.json" DRUMMACHINE_EXIT_AFTER_MS=80000 "$bin" --share >>"$out/a.log" 2>&1 &
a=$!
trap 'kill $a ${b:-} $wm 2>/dev/null' EXIT
waitfor "$out/a.log" "window opened" || { say "A did not open"; exit 1; }
link=$(grep -m1 '^live link: ' "$out/a.log" | sed 's/^live link: //')
DRUMMACHINE_AUDIO=pipewire DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/b/settings.json" DRUMMACHINE_EXIT_AFTER_MS=80000 "$bin" --join "$link" >>"$out/b.log" 2>&1 &
b=$!
waitfor "$out/b.log" "window opened" || { say "B did not open"; exit 1; }
wa=$(xdotool search --pid $a 2>/dev/null | tail -1); wb=$(xdotool search --pid $b 2>/dev/null | tail -1)
xdotool windowmove "$wa" 0 0; xdotool windowmove "$wb" 180 60
click() { xdotool windowactivate --sync "$1" 2>/dev/null; xdotool windowraise "$1"; sleep 0.3; xdotool mousemove --window "$1" "$2" "$3"; sleep 0.2; xdotool click 1; sleep 0.3; }
key() { xdotool windowactivate --sync "$1" 2>/dev/null; sleep 0.2; xdotool key "$2"; sleep 0.2; }
waitfor "$out/b.log" "message: Waiting for the host" || true
sleep 1.5
click "$wa" 40 140
check "B follows A" waitfor "$out/b.log" "live: following; [1-9]"
sleep 1
shot 01-joined
# both play the loop (B's playing is its own; it follows A's project read-only)
key "$wa" space; key "$wb" space
click "$wa" "${DRY_X:-56}" "${ALONG_Y:-176}"
check "A streams its dry voices" waitfor "$out/a.log" "live: dry on"
sleep 5
click "$wa" "${TAKE_X:-150}" "${ALONG_Y:-176}"
check "A shares its last loop as a take" waitfor "$out/a.log" "live: take published"
shot 02-take
click "$wb" "${PTAKE_X:-250}" "${ALONG_Y:-176}"
check "B plays A's take" waitfor "$out/b.log" "live: along on .* take"
sleep 3
check "B received the whole take" waitfor "$out/b.log" "live: along slot=. from=.* take_frames=[1-9]"
say "take: $(grep 'live: along slot=.*take_frames=[1-9]' "$out/b.log" | tail -1 | sed 's/^live: //')"
click "$wb" "${PTAKE_X:-250}" "${ALONG_Y:-176}"
click "$wb" "${PLIVE_X:-366}" "${ALONG_Y:-176}"
check "B plays A live" waitfor "$out/b.log" "live: along on .* live"
sleep 7
shot 03-live
last=$(grep 'live: along slot=.*take_frames=0 frames=[1-9]' "$out/b.log" | tail -1)
check "B receives A's live dry stream" test -n "$last"
say "live (two processes, loopback, direct): ${last#live: }"
check "no live frame missed its slot" grep -q "late=0$" <<<"$last"
check "one bar of delay was chosen" grep -q "bars=1 " <<<"$last"
say "A's live lines:"; grep '^live:' "$out/a.log" | sed 's/link .*/link (elided)/' | tee -a "$report"
say "B's live lines (last 6):"; grep '^live:' "$out/b.log" | tail -6 | tee -a "$report"
[ $fail = 0 ] && say "ALL PASS" || say "SOME FAILED"
exit $fail
