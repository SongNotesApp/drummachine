#!/bin/bash
# Runs inside the virtual X server (called by run-collab.sh).
set -uo pipefail
out=$1 bin=$2 collab=$3
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
report=$out/report.txt; : >"$report"
fail=0
say() { echo "## $*" | tee -a "$report"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fail=1; fi; }
waitfor() { for _ in $(seq "${3:-100}"); do grep -q -- "$2" "$1" && return 0; sleep 0.1; done; return 1; }
count() { grep -c -- "$2" "$1" 2>/dev/null || true; }
waitcount() { for _ in $(seq "${4:-100}"); do [ "$(count "$1" "$2")" -ge "$3" ] && return 0; sleep 0.1; done; return 1; }
shot() { import -window root "$out/$1.png" 2>/dev/null && echo "## screenshot $1.png (virtual display)" >>"$report"; }
window_of() { xdotool search --pid "$1" 2>/dev/null | tail -1; }
focus() { xdotool windowactivate --sync "$1" 2>/dev/null || xdotool windowfocus "$1"; sleep 0.3; }
click() { xdotool mousemove "$1" "$2"; sleep 0.3; xdotool click 1; sleep 0.5; }
stop_at() { [ "${STOP_AT:-}" = "$1" ] && { say "stopped at $1"; exit 0; }; }
openbox --config-file "$(dirname "$0")/openbox-rc.xml" >"$out/wm.log" 2>&1 & wm=$!
sleep 1
run_collab() {
  local name=$1; shift
  SONGNOTES_REGISTRY="$out/reg-$name" COLLAB_HOME="$out/$name" COLLAB_LISTEN=/ip4/127.0.0.1/tcp/0 COLLAB_DISCOVERY=off COLLAB_LINK_ADDRS=1 \
    COLLAB_LOG=1 COLLAB_EXIT_AFTER_MS=150000 "$collab" "$@" >>"$out/$name.log" 2>&1 &
  echo $!
}
run_dm() {
  local log=$1; shift
  SONGNOTES_REGISTRY="$out/reg-guest" DRUMMACHINE_COLLAB="$collab" DRUMMACHINE_STAGE_STORE="$out/dm/stage.json" DRUMMACHINE_OUTPUT=none \
    DRUMMACHINE_LOG=1 DRUMMACHINE_CONFIG="$out/dm/settings.json" DRUMMACHINE_EXIT_AFTER_MS=120000 "$bin" "$@" >>"$out/$log.log" 2>&1 &
  echo $!
}
mkdir -p "$out/dm"

host=$(run_collab host)
trap 'kill $host ${guest:-} ${dm:-} ${dm2:-} $wm 2>/dev/null' EXIT
check "the host's collab window opens" waitfor "$out/host.log" "window opened"
hw=$(window_of $host); xdotool windowmove "$hw" 0 0; focus "$hw"
xdotool key ctrl+n; xdotool type --delay 30 "Jam"; xdotool key Return
check "the host creates a project" waitfor "$out/host.log" "Created Jam"
pid=$(grep -o 'Created Jam ([^)]*)' "$out/host.log" | head -1 | sed 's/.*(\(.*\))/\1/')
say "project $pid"
xdotool key ctrl+shift+l
check "an open viewer link" waitfor "$out/host.log" "collab: link: weirdnet-songnotes://join/"
link=$(grep -o 'weirdnet-songnotes://join/[^ ]*' "$out/host.log" | tail -1)

guest=$(run_collab guest "$link")
check "the guest's collab window opens" waitfor "$out/guest.log" "window opened"
tr '\0' '\n' </proc/$guest/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR)=' | tee -a "$report"
gw=$(window_of $guest); xdotool windowmove "$gw" 600 0; focus "$gw"
waitfor "$out/guest.log" "A join link" >/dev/null
xdotool key Return
check "the guest is in, as a viewer" waitfor "$out/guest.log" "in as Viewer" 150
check "the guest's collab app lists itself for stage apps" waitfor "$out/guest.log" "listed for stage apps" 50

dm=$(run_dm dm --collab "$pid")
check "the guest's drum machine opens in collab mode" waitfor "$out/dm.log" "collab: stage app for project" 150
check "the drum machine window opens" waitfor "$out/dm.log" "window opened" 150
dw=$(window_of $dm); xdotool windowmove "$dw" 250 120
check "the collab app answers: viewer, from the host" waitfor "$out/dm.log" "live: collab: viewer" 150
check "edits are read only, with the host's reason" waitfor "$out/dm.log" "live: edits: collab:" 50
check "the guest's collab app hears the drum machine's status" waitfor "$out/guest.log" "collab: drummachine in $pid:" 100
sleep 2; focus "$dw"; shot 01-viewer
stop_at viewer

say "== Open in Collab asks the running collab app =="
click_in() { xdotool mousemove --window "$1" "$2" "$3"; sleep 0.3; xdotool click 1; sleep 0.5; }
click_in "$dw" 67 137
check "the collab app is asked to open the project" waitfor "$out/guest.log" "a stage app opens weirdnet-songnotes://collab/$pid/collab" 50
check "the drum machine says so" waitfor "$out/dm.log" "Opened in the collab app" 30
click_in "$dw" 190 137
check "Why read only? opens the settings panel" waitfor "$out/guest.log" "Opened the settings panel" 50
sleep 1; shot 02-opened

say "== the host makes the guest an editor =="
focus "$hw"; xdotool key ctrl+2; sleep 1; shot 03-host-people
stop_at host-people
click 462 397   # → Editor on the guest's row (below the talkback controls since C6)
check "the host makes the guest an editor" waitfor "$out/host.log" "is now Editor" 30
check "the drum machine follows: edits allowed" waitfor "$out/dm.log" "live: edits: allowed" 150
check "the strip says editor" waitfor "$out/dm.log" "live: collab: editor" 100
focus "$dw"; sleep 1; shot 04-editor

say "== the guest closes the collab app: the stored certificate decides =="
kill $guest; wait $guest 2>/dev/null
check "the drum machine falls back to the stored record" waitfor "$out/dm.log" "live: collab: editor · .*stored" 200
no_lock_after() { local n; n=$(grep -n "live: edits: allowed" "$1" | tail -1 | cut -d: -f1); [ -n "$n" ] && ! tail -n +"$n" "$1" | grep -q "live: edits: collab:"; }
check "edits stay allowed (no new lock since)" no_lock_after "$out/dm.log"
focus "$dw"; sleep 1; shot 05-stored
kill $dm; wait $dm 2>/dev/null
dm2=$(run_dm dm2 --collab "weirdnet-songnotes://collab/$pid/stage")
check "a drum machine started with the collab app closed opens" waitfor "$out/dm2.log" "window opened" 150
check "it takes the stored certificate: editor, edits allowed" waitfor "$out/dm2.log" "live: collab: editor" 100
check "it knows the collab app is not running" waitfor "$out/dm2.log" "the collab app is not running" 100
check "its edits are not locked" sh -c "! grep -q \"live: edits: collab:\" \"$out/dm2.log\""
dm2w=$(window_of $dm2); focus "$dm2w"; sleep 1; shot 06-restarted
say "== no stage-app path changes a role, a link or a grant =="
src=$(cd "$(dirname "$0")/../.." && pwd)/crates
check "the drum machine never uses the /songnotes/collab client (the only way to change roles, links and grants)" sh -c "! grep -rn \"service::client\" \"$src\"/*/src"
check "collab mode refuses the standalone session flags" sh -c "\"$bin\" --collab $pid --share 2>&1 | grep -q \"leave out --share and --join\""
say "result: $([ $fail = 0 ] && echo all passed || echo FAILURES)"
exit $fail
