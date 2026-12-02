#!/bin/bash
# Runs inside the virtual X server (called by run-xvfb.sh). Drives the spike with xdotool and writes a log.
set -uo pipefail
out=$1 bin=$2
[ -z "${WAYLAND_DISPLAY:-}" ] || { echo "refusing: WAYLAND_DISPLAY is set" >&2; exit 3; }
case "${DISPLAY:-}" in :0|:1|"") echo "refusing: DISPLAY=${DISPLAY:-unset} is not a virtual server" >&2; exit 3;; esac
log=$out/app.log
: >"$log"
say() { echo "## $*" | tee -a "$log"; }
case "${WM:-openbox}" in
  openbox) openbox >"$out/wm.log" 2>&1 & wm=$!;;
  # xfwm4 advertises _GTK_FRAME_EXTENTS (openbox 3.6.1 does not) and carries its own compositor.
  xfwm4) xfwm4 --compositor=on --replace >"$out/wm.log" 2>&1 & wm=$!; sleep 2;;
  *) echo "unknown WM=$WM" >&2; exit 3;;
esac
sleep 1
# COMPOSITOR=picom|xcompmgr starts a compositor inside the virtual X server (GPUI only drops the WM frame when one runs).
comp=
case "${COMPOSITOR:-}" in
  picom) picom --backend xrender >"$out/compositor.log" 2>&1 & comp=$!; sleep 1;;
  xcompmgr) xcompmgr >"$out/compositor.log" 2>&1 & comp=$!; sleep 1;;
esac
SPIKE_EXIT_AFTER_MS=120000 SPIKE_BUFFER=${SPIKE_BUFFER:-256} "$bin" >>"$log" 2>&1 &
pid=$!
trap 'kill $pid $wm $comp 2>/dev/null' EXIT
for _ in $(seq 50); do grep -q "window opened" "$log" && break; sleep 0.2; done
grep -q "window opened" "$log" || { say "window did not open"; cat "$log"; exit 1; }
sleep 1
say "app pid $pid; environment check:"
tr '\0' '\n' </proc/$pid/environ | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_RUNTIME_DIR|PIPEWIRE_RUNTIME_DIR)=' | tee -a "$log"
win=$(xdotool search --pid $pid 2>/dev/null | tail -1)
say "window id $win"
xdotool windowfocus "$win" 2>/dev/null; sleep 0.3
geom() { xdotool getwindowgeometry --shell "$win" | tr '\n' ' '; echo; }
state() { xprop -id "$win" _NET_WM_STATE WM_STATE 2>&1 | tr '\n' ' '; echo; }
say "initial geometry: $(geom)"
say "initial state: $(state)"
shot() { import -window root "$out/$1.png" 2>/dev/null && say "screenshot $1.png (virtual display)"; }
shot 01-start

if [ "${DRIVE_MODE:-full}" = tiling ]; then
  say "== tiling window manager mode (XDG_CURRENT_DESKTOP=${XDG_CURRENT_DESKTOP:-}) =="
  shot 05-tiling
  eval "$(xdotool getwindowgeometry --shell "$win")"; W=$WIDTH
  xdotool mousemove --window "$win" $((W - 100)) 16; sleep 0.2; xdotool click 1; sleep 0.3
  xdotool mousemove --window "$win" $((W - 60)) 16; sleep 0.2; xdotool click 1; sleep 0.3
  say "clicks where min and max sit in the normal bar done; control lines so far: $(grep -c "^control" "$log")"
  xdotool mousemove --window "$win" $((W - 20)) 16; sleep 0.2; xdotool click 1; sleep 1
  if kill -0 $pid 2>/dev/null; then say "close: process still running"; else say "close: process exited"; fi
  say "controls seen: $(grep "^control" "$log" | tr "\n" " ")"
  exit 0
fi
say "== Spike 5: keys =="
say "-- single tap a, s"
xdotool key a; sleep 0.2; xdotool key s; sleep 0.3
say "-- held a for 1.2 s (server autorepeat)"
xdotool keydown a; sleep 1.2; xdotool keyup a; sleep 0.3
say "-- chord a+s+d+f, held, then released one by one"
xdotool keydown a keydown s keydown d keydown f; sleep 0.3; shot 02-chord
xdotool keyup a; sleep 0.1; xdotool keyup d; sleep 0.1; xdotool keyup s keyup f; sleep 0.3
say "-- modifiers: ctrl+a, shift+a, alt+a"
xdotool key ctrl+a; sleep 0.2; xdotool key shift+a; sleep 0.2; xdotool key alt+a; sleep 0.3
say "-- semicolon, and a non-pad key (space)"
xdotool key semicolon; sleep 0.2; xdotool key space; sleep 0.3
say "-- keys under another layout (setxkbmap cz): physical keys at the a, s, 4 and ; positions"
if command -v setxkbmap >/dev/null; then
  setxkbmap cz 2>&1 | tee -a "$log"; sleep 0.5
  xdotool key a; sleep 0.2; xdotool key 4; sleep 0.2; xdotool key semicolon; sleep 0.2; xdotool key z; sleep 0.3
  setxkbmap us; sleep 0.3
else
  say "setxkbmap not installed, skipped"
fi

say "-- key-to-sound: 30 taps of a, 150 ms apart"
for i in $(seq 30); do
  t0=$(date +%s%N); echo "tap-invoked wall_ns=$t0" >>"$log"
  xdotool key a; sleep 0.15
done

say "== Spike 6: window =="
say "-- drag the bar by 120,80"
xdotool mousemove --window "$win" 200 16; sleep 0.2
before=$(geom)
xdotool mousedown 1; sleep 0.2
for d in "10 5" "30 20" "40 30" "40 25"; do xdotool mousemove_relative --sync $d; sleep 0.15; done
xdotool mouseup 1; sleep 0.4
say "geometry before: $before"; say "geometry after:  $(geom)"
say "-- resize from the right edge (+100) and bottom edge (+60)"
eval "$(xdotool getwindowgeometry --shell "$win")"; w0=$WIDTH; h0=$HEIGHT
xdotool mousemove --window "$win" $((w0 - 2)) $((h0 / 2)); sleep 0.2
xdotool mousedown 1; sleep 0.2; xdotool mousemove_relative --sync 50 0; xdotool mousemove_relative --sync 50 0; sleep 0.2; xdotool mouseup 1; sleep 0.4
say "after right-edge drag: $(geom)"
eval "$(xdotool getwindowgeometry --shell "$win")"; w1=$WIDTH; h1=$HEIGHT
xdotool mousemove --window "$win" $((w1 / 2)) $((h1 - 2)); sleep 0.2
xdotool mousedown 1; sleep 0.2; xdotool mousemove_relative --sync 0 30; xdotool mousemove_relative --sync 0 30; sleep 0.2; xdotool mouseup 1; sleep 0.4
say "after bottom-edge drag: $(geom)"
eval "$(xdotool getwindowgeometry --shell "$win")"; W=$WIDTH
shot 03-moved-resized
say "-- maximize (max button), then restore (max button again)"
xdotool mousemove --window "$win" $((W - 60)) 16; sleep 0.2; xdotool click 1; sleep 0.8
say "after max: $(geom) $(state)"
shot 04-maximized
eval "$(xdotool getwindowgeometry --shell "$win")"; Wm=$WIDTH
xdotool mousemove --window "$win" $((Wm - 60)) 16; sleep 0.2; xdotool click 1; sleep 0.8
say "after restore: $(geom) $(state)"
say "-- maximize with a double click on the bar, and again to restore"
xdotool mousemove --window "$win" 100 16; sleep 0.2; xdotool click --repeat 2 --delay 80 1; sleep 0.8
say "after double-click: $(geom) $(state)"
xdotool mousemove --window "$win" 100 16; sleep 0.2; xdotool click --repeat 2 --delay 80 1; sleep 0.8
say "after second double-click: $(geom) $(state)"
say "-- minimize (min button)"
eval "$(xdotool getwindowgeometry --shell "$win")"; W=$WIDTH
xdotool mousemove --window "$win" $((W - 100)) 16; sleep 0.2; xdotool click 1; sleep 0.8
say "after min: $(state)"
xdotool windowmap "$win" 2>/dev/null; xdotool windowactivate "$win" 2>/dev/null; sleep 0.8
say "after re-activate: $(state)"
say "-- close (close button)"
eval "$(xdotool getwindowgeometry --shell "$win")"; W=$WIDTH
xdotool mousemove --window "$win" $((W - 20)) 16; sleep 0.2; xdotool click 1; sleep 1
if kill -0 $pid 2>/dev/null; then say "close: process still running"; else say "close: process exited"; fi
say "done"
