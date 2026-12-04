#!/usr/bin/env bash
# The P7 check on a headless emulator (or a phone over USB): the phone panels driven through the real app and engine.
# Portrait: bars, steps per bar, undo, the pad sheet (long press, a typed name and plugin value, a switch, Hold pad), Edit pads (add a
# pad), a recorded pass muted from the timeline (at the top), the loop bank and the arrangement (R2b, a saved loop renamed, a clip dragged), the collaborators slide-over and
# the lock. Then landscape (the rail and a
# slide-over with live pads), a tablet-sized screen (wm size), and the project after a force stop. Each step is checked against
# the app's status messages in logcat ("DM message: ...") and leaves a screenshot.
#
#   scripts/android/run-phone.sh             build, boot an emulator if none, run, write $OUT
#   NO_BUILD=1 scripts/android/run-phone.sh  reuse the last APK
#   PHONE=1 scripts/android/run-phone.sh     the same on a phone over USB (an arm64 build; the first USB device unless SERIAL is
#                                            set). It changes the phone's screen size for the tablet step and puts it back.
#
# Environment: ANDROID_HOME (default ~/Android/Sdk), AVD (Medium_Phone_API_37.0), SERIAL (emulator-5600), OUT (./phone-run),
# KEEP_EMULATOR=1 to leave it running. The emulator runs with no window and no audio, read only, under `env -i`, so it never
# touches a desktop session (and the emulator has no sound: nothing here checks audio or latency).
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$PWD
: "${ANDROID_HOME:=$HOME/Android/Sdk}"
: "${AVD:=Medium_Phone_API_37.0}"
ADB=$ANDROID_HOME/platform-tools/adb
if [ -n "${PHONE:-}" ]; then
  : "${SERIAL:=$("$ADB" devices | awk 'NR > 1 && $2 == "device" && $1 !~ /^emulator-/ { print $1; exit }')}"
  [ -n "$SERIAL" ] || { echo "PHONE=1: no phone in adb devices (USB debugging on, allowed?)" >&2; exit 1; }
  ABI=android-arm64
else
  : "${SERIAL:=emulator-5600}"
  ABI=android-x64
fi
: "${OUT:=$ROOT/phone-run}"
mkdir -p "$OUT"
SHOTS=$OUT
. "$ROOT/scripts/android/ui.sh"
PKG=app.songnotes.drummachine
fails=0
say() { printf '== %s\n' "$*" | tee -a "$OUT/report.txt"; }
check() { local d=$1; shift; if "$@"; then say "PASS $d"; else say "FAIL $d"; fails=$((fails + 1)); fi; }
die() { say "FAIL $*"; exit 1; }

APK=$ROOT/app/build/app/outputs/flutter-apk/app-debug.apk
if [ -z "${NO_BUILD:-}" ]; then
  say "building the APK ($ABI, semantics on for uiautomator)"
  (cd app && flutter build apk --debug --target-platform "$ABI" --dart-define=DM_SEMANTICS=true) > "$OUT/build.log" 2>&1 || die "APK build (see $OUT/build.log)"
fi

EMU_PID= EMU_RUN=
if [ -z "${PHONE:-}" ] && ! "$ADB" devices | grep -q "^$SERIAL\s*device"; then
  say "starting the emulator headless ($AVD on $SERIAL)"
  EMU_RUN=$(mktemp -d)
  env -i HOME="$HOME" ANDROID_HOME="$ANDROID_HOME" ANDROID_SDK_ROOT="$ANDROID_HOME" XDG_RUNTIME_DIR="$EMU_RUN" \
    PATH="$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:/usr/bin:/bin" \
    emulator -avd "$AVD" -port "${SERIAL#emulator-}" -no-window -no-audio -read-only -no-snapshot \
    -no-boot-anim -gpu swiftshader_indirect > "$OUT/emulator.log" 2>&1 &
  EMU_PID=$!
fi
cleanup() {
  ad shell wm size reset >/dev/null 2>&1 || true
  ad shell wm density reset >/dev/null 2>&1 || true
  ad shell wm user-rotation free >/dev/null 2>&1 || true
  ad shell settings put system accelerometer_rotation 1 >/dev/null 2>&1 || true
  ad logcat -d > "$OUT/logcat.txt" 2>/dev/null || true
  if [ -n "$EMU_PID" ] && [ -z "${KEEP_EMULATOR:-}" ]; then
    # `emu kill` can answer OK and leave qemu running (the launcher has already exited, so $EMU_PID is gone): wait for
    # the qemu this script started (matched by its AVD and port) and stop it if it stays.
    local q; q="-avd $AVD -port ${SERIAL#emulator-} -no-window"
    ad emu kill >/dev/null 2>&1 || true
    for _ in $(seq 20); do pgrep -f -- "$q" >/dev/null || break; sleep 1; done
    pkill -f -- "$q" 2>/dev/null || true
    rm -rf "$EMU_RUN"
  fi
}
trap cleanup EXIT
ad wait-for-device
until [ "$(ad shell getprop sys.boot_completed | tr -d '\r')" = 1 ]; do sleep 2; done
ad shell svc power stayon true
ad shell input keyevent KEYCODE_WAKEUP
ad shell wm dismiss-keyguard >/dev/null 2>&1 || true
ad shell settings put system accelerometer_rotation 0
ad shell wm user-rotation lock 0 >/dev/null 2>&1 || ad shell settings put system user_rotation 0

say "installing a fresh copy"
ad uninstall "$PKG" >/dev/null 2>&1 || true
ad install -r "$APK" > "$OUT/install.log" 2>&1 || die "install (see $OUT/install.log)"
ad logcat -c

# msg REGEX [SECONDS]: waits for a status message matching REGEX in logcat.
msg() {
  local re=$1 secs=${2:-15} i=0
  while [ "$i" -lt "$((secs * 2))" ]; do
    ad logcat -d -s flutter:I 2>/dev/null | grep -Eq "DM message: .*$re" && return 0
    sleep 0.5; i=$((i + 1))
  done
  return 1
}
# tap_label REGEX: taps the first widget whose text or label matches.
tap_label() { ui_tap "$1" 20 >/dev/null; }
# long_press REGEX: rests a finger on the first widget whose label matches for 700 ms.
long_press() {
  local hit; hit=$(ui_wait "$1" 20) || return 1
  local y=${hit##*|} rest=${hit%|*}; local x=${rest##*|}
  ad shell input swipe "$x" "$y" "$x" "$y" 700; sleep 1
}
# drag_label REGEX DX: rests a finger on the widget whose label matches and moves it DX pixels sideways over 800 ms.
drag_label() {
  local hit; hit=$(ui_wait "$1" 20) || return 1
  local y=${hit##*|} rest=${hit%|*}; local x=${rest##*|}
  ad shell input swipe "$x" "$y" "$((x + $2))" "$y" 800; sleep 1
}
# set_field TEXT: replaces the text in the dialog's field and presses Set.
set_field() {
  ui_field 1
  ad shell input keyevent KEYCODE_MOVE_END
  for _ in $(seq 12); do ad shell input keyevent KEYCODE_DEL; done
  ui_type "$1"
  tap_label '^Set$'
  ui_hide_keyboard
}
# type_into REGEX TEXT: taps the value whose label matches to open its dialog (again if a tap lands while the screen is
# still settling), then types TEXT and presses Set.
type_into() {
  local i
  for i in 1 2 3; do
    tap_label "$1"
    seen '^Set$' 5 && { set_field "$2"; return; }
  done
  echo "type_into: no dialog after tapping /$1/" >&2; return 1
}
# seen REGEX: a widget whose label matches is on screen.
seen() { ui_wait "$1" "${2:-10}" >/dev/null; }
# rotate 0|1: portrait or landscape, waiting until the screen has turned (a fresh emulator takes a few seconds).
rotate() {
  ad shell wm user-rotation lock "$1" >/dev/null 2>&1 || ad shell settings put system user_rotation "$1"
  local want; want=$([ "$1" = 1 ] && echo wide || echo tall)
  for _ in $(seq 20); do
    local wh; wh=$(ad exec-out screencap -p | identify -format '%w %h' - 2>/dev/null)
    local w=${wh% *} h=${wh#* }
    if [ -n "$w" ] && { { [ "$want" = wide ] && [ "$w" -gt "$h" ]; } || { [ "$want" = tall ] && [ "$h" -gt "$w" ]; }; }; then sleep 1; return 0; fi
    sleep 1
  done
  return 1
}
stop_at() { [ "${STOP_AT:-}" = "$1" ] && { say "stopped at $1"; exit 0; }; return 0; }

say "starting the app"
ad shell am start -n "$PKG/.MainActivity" >/dev/null
for _ in $(seq 60); do ad logcat -d -s flutter:I | grep -q "DM engine:" && break; sleep 1; done
engine=$(ad logcat -d -s flutter:I | grep -o "DM engine: .*" | head -1)
say "$engine"
check "the engine starts" sh -c "echo '$engine' | grep -vq ERROR"
ui_wait 'Kick' 60 >/dev/null || die "no pads on screen"
ui_shot 01-start
stop_at start

say "-- portrait: bars, steps per bar, undo"
tap_label '^One bar more$'
check "+ makes the loop two bars" msg "Loop: 2 bars"
tap_label '^1/16 ▾'
tap_label '^1/8T$'
check "steps per bar from the list" msg "1/8T: 12 steps a bar"
ui_shot 02-two-bars-triplets
tap_label '^Undo'
check "Undo takes back the steps per bar" msg "Undid the steps per bar change"
type_into '^2 bars$' 3
check "a typed loop length" msg "Loop: 3 bars"
tap_label '^Clone bar 1:'
check "the clone button over bar 1 copies it after it" msg "Cloned bar 1 into bar 2 \(the loop is 4 bars\)"
ui_shot 02b-cloned-bar
tap_label '^Undo'
check "Undo takes the clone back" msg "Undid cloning the bar"
stop_at bars

say "-- the pad sheet: long press, a typed name, a typed plugin value, a switch"
long_press '^Snare'
check "a long press opens the pad sheet" seen '^Plugins$'
ui_shot 03-pad-sheet
type_into '^Snare$' 'Clap 2'
check "the pad name is typed" msg "Clap 2"
ui_shot 04-sheet-named
stop_at sheet
tap_label '^Expand the sheet$'
check "the sheet drags to full height" seen '^Shrink the sheet$'
tap_label '^Add$'
tap_label '^pitch$'
check "a plugin is added from the list" seen '^Undo adding the plugin$'
type_into '^0 st$' -3
check "a plugin number is typed (a minus allowed)" msg "semitones -3 st"
type_into '^-3 st$' 30
check "a typed number beyond the range is held to it and the message says so" msg "semitones limited to 24 st \(allowed -24 to 24\)"
tap_label '^Turn preserve_length'
check "an on/off setting is a switch" seen 'Undo the preserve_length setting change'
tap_label '^good$'
tap_label '^fast$'
check "a fixed choice is a list" seen 'Undo the quality setting change'
ui_shot 05-plugin-settings
tap_label '^Hold pad$'
check "Hold pad holds the pad on the phone" msg "Holding Clap 2"
tap_label '^Turn preserve_length'
check "a change while it is held is accepted" seen 'Undo the preserve_length setting change'
tap_label '^Hold pad$'
check "Hold pad again lets go" msg "Let go of Clap 2"
tap_label '^Close$'
stop_at plugin

say "-- Edit pads: add a pad"
tap_label '^Show menu$'
tap_label '^Edit pads$'
check "Edit pads mode is on" seen '^Editing pads'
tap_label '^Pad$'
check "the add tile adds a pad" msg "Added pad 9"
ui_shot 06-edit-pads
tap_label '^Show menu$'
tap_label '^Edit pads$'
stop_at edit

say "-- record a pass, select it, then mute it from its menu on the timeline at the top"
kick=$(ui_wait '^Kick$' 10); kx=${kick%|*}; kx=${kx##*|}; ky=${kick##*|}
play=$(ui_wait '^Play$' 10); px=${play%|*}; px=${px##*|}; py=${play##*|}
tap_label '^Arm recording$'
# While the loop plays the screen redraws every frame and uiautomator cannot read it, so play and pause by place.
ad shell input tap "$px" "$py"
for _ in $(seq 16); do ad shell input tap "$kx" "$ky"; sleep 0.4; done
sleep 3
ad shell input tap "$px" "$py"
check "a pass is recorded" msg "Recorded pass 1" 20
tap_label '^Disarm$'
# Stop ends the recording in progress (a paused one stays open, and a pass cannot be selected while one is)
tap_label '^Stop$'
check "the timeline at the top shows the pass" seen '^1 / [0-9]+ hits'
ui_shot 07-timeline
tap_label '^1 / [0-9]+ hits'
check "a tap selects the pass" msg "Pass 1 selected: it plays alone"
check "the timeline marks it" seen '^1 \(selected\) / [0-9]+ hits'
tap_label '^Loop$'
check "the loop strip says it is editing the pass" seen '^Editing pass 1'
ui_shot 07b-pass-selected
tap_label '^1 \(selected\) / [0-9]+ hits'
check "a tap on the selected pass clears it" msg "No pass selected"
long_press '^1 / [0-9]+ hits'
tap_label '^Mute$'
check "a long press opens its menu, which mutes it" msg "Muted the pass"
ui_shot 08-pass-muted
tap_label '^Loop$'
stop_at timeline

say "-- the loop bank and the arrangement (R2b)"
tap_label '^Bank$'
tap_label '^Save loop$'
check "Save loop puts the strip in the bank" msg 'Saved "Loop 1" to the bank'
check "the bank lists it" seen '^Loop 1 · [0-9]+ bars?$'
type_into '^Rename$' Groove
check "a saved loop is renamed from the bank" msg 'Renamed to "Groove"'
check "the bank shows the new name" seen '^Groove · [0-9]+ bars?$'
tap_label '^Undo'
check "Undo takes the rename back" msg "Undid renaming the saved loop"
tap_label '^Add to the end of the arrangement$'
check "+ lines it up on the arrangement" msg '"Loop 1" is on the arrangement at bar 1'
tap_label '^Loop 1 · [0-9]+ bars?$'
check "a tap loads it onto the loop strip" msg 'Loaded "Loop 1" onto the loop strip'
tap_label '^Loop 1$'
tap_label '^A bar later$'
check "the selected clip moves a bar later" msg "Clip 1 starts on bar 2"
dpb=$(( $(ad shell wm density | tr -dc '0-9\n' | tail -1) * 44 / 160 ))   # one bar is 44 dp
drag_label '^Loop 1$' $(( dpb * 2 + dpb / 5 ))
check "dragging the clip two bars right moves it" msg "Clip 1 starts on bar 4"
ui_shot 08a-clip-dragged
tap_label '^Done$'
tap_label '^Plays$'
ui_shot 08b-bank
tap_label '^Remove from the bank'
check "removing the saved loop takes its clip too" msg 'Removed "Loop 1" from the bank and 1 clip from the arrangement'
tap_label '^Undo'
check "Undo brings both back" msg "Undid removing the saved loop"
check "the clip is back" seen '^Loop 1$'
tap_label '^Loop$'
stop_at bank

say "-- the collaborators slide-over and the lock"
tap_label '^People$'
check "the slide-over says the phone has no session yet" seen 'Not in a session'
ui_shot 09-people-portrait
tap_label '^Close$'
tap_label '^Show menu$'
tap_label '^Lock screen'
check "the lock leaves Unlock" seen '^Unlock$'
ui_shot 10-locked
tap_label '^Unlock$'
stop_at lock

say "-- landscape: the rail, and a slide-over with the pads live"
rotate 1
sleep 3
check "landscape shows the pads" seen '^Kick$'
ui_shot 11-landscape
tap_label '^Collaborators$'
check "the slide-over opens from the rail" seen 'Not in a session'
ui_shot 12-landscape-people
tap_label '^Close$'
rotate 0
sleep 2
stop_at landscape

say "-- a tablet-sized screen (wm size 1600x2560 at 320 dpi: 800 dp on the short side)"
ad shell wm size 1600x2560
ad shell wm density 320
sleep 4
tablet_both() { seen '^Kick$' && seen '^1 \(muted\) / [0-9]+ hits'; }
check "the tablet shows the loop strip and the timeline at once" tablet_both
ui_shot 13-tablet-portrait
rotate 1
sleep 4
check "in landscape the collaborators panel is always there" seen 'Not in a session'
ui_shot 14-tablet-landscape
rotate 0
ad shell wm size reset
ad shell wm density reset
sleep 3
stop_at tablet

say "-- save, force stop, reopen"
tap_label '^Show menu$'
tap_label '^Save project$'
check "the project is saved" msg "Saved"
ad shell am force-stop "$PKG"
ad logcat -c
ad shell am start -n "$PKG/.MainActivity" >/dev/null
check "the typed pad name comes back after a force stop" seen '^Clap 2$' 60
check "so does the added pad" seen '^9$' 10
ui_shot 15-reopened

say "result: $([ $fails = 0 ] && echo all passed || echo "$fails failed")"
exit "$fails"
