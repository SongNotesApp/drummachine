# Android app (P7)

A Flutter pad UI over the same Rust session the desktop uses. Dart holds no audio or project logic.

```
app/ (Flutter, Dart)  --flutter_rust_bridge-->  crates/drummachine-bridge  -->  drummachine-session  -->  drummachine-core + weirdnet-audio-engine (cpal AAudio)
```

## Pieces

- `crates/drummachine-bridge` (package `drummachine_bridge`, with an underscore on purpose: cargokit looks for `lib<package>.so` and cargo writes the file with underscores). The Session is not `Send`, so it lives on one control thread that polls every 20 ms; each bridge call sends a closure to that thread and waits for the reply. `src/api/mod.rs` is the only module flutter_rust_bridge scans; shared state is kept out of it (`host.rs`, `audio.rs`). Calls: start, snapshot (pads, lit pads, loop strip, transport, tempo, bars, steps per bar, undo label, message), `touch_down`/`touch_up`/`release_touches` per finger, transport, tempo typed as text, step toggle, save, export (WAV only); and for the panels: undo, bars, steps per bar, typed values (`type_value`), add and remove pads, the pad detail and plugin chain, the timeline, pass mute and delete.
- `app/lib`: `backend.dart` (a `DrumBackend` interface, the real one over the bridge, a fake for widget tests), `ui/pad_grid.dart` (each pad is its own `Listener`, so a finger belongs to the pad it went down on and a cancel releases like a lift; several fingers play several pads), `ui/loop_strip.dart` (tap a step), `ui/transport.dart` (play, stop, record, undo, tempo with `-`/`+` and a typed value, a menu with save and export), `app.dart` (lifecycle: going to the background releases every pad and saves); the status line ends with the build's version (`version_label`, long-press for `version_about`, stamped by the bridge crate's `build.rs`).
- `app/android`: `MainActivity.kt` loads `drummachine_bridge` and calls `nativeInit` (the JavaVM and `ndk_context` step cpal's AAudio backend needs). minSdk 26 (libaaudio). `app/android/app/build.gradle.kts` (task `copyLibcxx<Variant>`, Variant API) copies `libc++_shared.so` for every ABI from the NDK the build uses into the APK, because signalsmith-stretch is C++ and the bridge library NEEDs it; without it the app dies in `MainActivity.onCreate` with `UnsatisfiedLinkError: library "libc++_shared.so" not found` (1.0.1 and 1.1.0 shipped that way). `scripts/dist-android.sh` fails if an apk lacks it.
- Project data lives in the app's files directory (`files/project`). Save project… also writes the project as one `.songnotes` file wherever the system file picker says, Open project… reads one back (it replaces the app's copy, so it asks first and offers Save first), and Export mix and Export sound ask where the WAV goes (`lib/files.dart`, `file_picker`).

## Build and run

Needs Flutter (3.50 here), the Android SDK with NDK 28.2 (`ANDROID_HOME`), and rustup. cargokit installs the Rust Android targets it needs.

```sh
export ANDROID_HOME=$HOME/Android/Sdk ANDROID_SDK_ROOT=$HOME/Android/Sdk
cd app
flutter pub get
flutter test                                       # widget tests, no device
flutter build apk --release --target-platform android-arm64   # a phone
flutter build apk --debug --target-platform android-x64       # the emulator
adb install -r build/app/outputs/flutter-apk/app-release.apk
adb shell am start -n app.songnotes.drummachine/.MainActivity
```

After changing `crates/drummachine-bridge/src/api`, regenerate the bindings with `flutter_rust_bridge_codegen generate` (config: `app/flutter_rust_bridge.yaml`) and commit `frb_generated.rs` and `app/lib/src/rust`.

Headless emulator (no window, no audio, nothing written to the AVD): `env -i HOME=$HOME PATH=$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:/usr/bin:/bin emulator -avd Medium_Phone_API_37.0 -no-window -no-audio -read-only -no-snapshot -no-boot-anim -gpu swiftshader_indirect`, then `adb wait-for-device` and poll `sys.boot_completed`. Logcat lines tagged `flutter` carry `DM engine:` (the audio device) and `DM message:` (the status line).

## The phone panels

- **Transport** (top in portrait, a left rail in landscape on a phone): play, stop, record, undo (its tooltip names what it takes back), Panic, the tempo and **Bars** (`-`/`+`, or tap the number and type), steps per bar (a list of the offered grids, 1/4 to 1/16T), **People** and the menu (Open project…, Save project…, Export mix…, Edit pads, Add a pad, Pad count…, Recording delay…, the play view, Lock screen).
- **Pads**: a tap plays, a long press (400 ms) opens the pad's sheet. More pads than fit go into banks with tabs (A, B, ...); the grid never scrolls. **Edit pads** mode (menu): a tap selects instead of playing, the `G` badge toggles the gate, and a `+` tile adds a pad.
- **Pad sheet** (a bottom sheet; its handle or a drag takes it to full height): the name (tap, type), the sound's waveform, Gate, Follow tempo and Hold pad (keeps the pad sounding; each change to its plugins plays it again, at most every 100 ms; closing the sheet or leaving the app lets go), Export sound, Remove pad, and the plugin chain: Add from the list, move up or down, bypass, remove, and every setting: numbers as a slider plus a typed value (a minus sign and a point allowed, held to the range with a message), on/off as a switch, fixed choices as a list.
- **Timeline and arrangement at the top**, above the pads: each recorded pass is a block with its hit count. A tap selects a pass: it plays alone and the strip shows its hits and a tap on a cell adds or removes that hit in the pass (a tap on the pass again clears the selection). A long press opens its menu: select, mute or remove. Under that is the arrangement lane: drag a clip sideways to move it (it follows the finger and shows the bar it lands on; it moves on release, one Undo), or tap it to move it a bar earlier or later or remove it, and Plays plays the arrangement.
- **Loop and Bank** (two pages under the pads; swipe or tap the dots; both at once on a tablet; a saved loop has a pencil that asks for a new name, 1 to 32 characters, undoable): the step grid scrolls sideways when the loop has more steps than fit. Each bar of the strip has a clone button above it (copies the bar into a new bar right after it). The Bank page has Save loop and the saved loops: a tap loads one onto the strip, or puts it into the recording from the next bar while recording. Its icons add it to the end of the arrangement or remove it.
- **Collaborators** (People): a slide-over that dims and blocks the pads in portrait and leaves them live in landscape. Sessions are not built on the phone yet, so it says so; a session is hosted or joined from the desktop.
- **Lock screen** (menu): the controls stop taking touches; the pads, Panic and Unlock stay live.
- **Tablet** (shortest side 600 dp or more): the timeline and arrangement at the top, the loop strip and the bank side by side under the pads, and in landscape the collaborators panel is always shown.

## The emulator check

`scripts/android/run-phone.sh` builds a debug APK with semantics on (`--dart-define=DM_SEMANTICS=true`, so `uiautomator` can see the widgets), boots `Medium_Phone_API_37.0` headless if no emulator is up (under `env -i` with a private `XDG_RUNTIME_DIR`: no window, no audio, read only, no snapshot), installs a fresh copy and drives the panels through the real app and engine. Each step is checked against the app's `DM message:` lines in logcat and leaves a screenshot. It writes `report.txt`, screenshots and `logcat.txt` to `$OUT` (default `./phone-run`) and stops the emulator it started (`KEEP_EMULATOR=1` leaves it). `NO_BUILD=1` reuses the last APK; `PHONE=1` runs the same on a phone over USB (arm64), changing the phone's screen size for the tablet step and putting it back.

## Try it on your phone (about 10 minutes)

You need an Android phone (8.0 or newer, 64-bit), a USB cable and the build machine. Nothing leaves the phone; you read the log over USB.

1. Developer mode, once: Settings, About phone, tap Build number seven times; Settings, System, Developer options, USB debugging on; plug the phone into the build machine and allow "USB debugging" (tick "Always allow"). `adb devices` must list the phone with `device` after its serial (not `unauthorized`).
2. Install the prebuilt arm64 release (22.2 MB, SHA-256 `06600010dc35770c1d8cc5c82b58dc30979c82b408f0a6b26a8e619bbdf61556`; it was built from 211f951):
   ```sh
   adb install -r ~/dm-android-apk/drummachine-0.0.1-arm64-release.apk
   adb logcat -c
   adb shell am start -n app.songnotes.drummachine/.MainActivity
   adb logcat -s flutter:I        # leave running; Ctrl-C when done
   ```
   If that file is gone, rebuild it from `app/` with the commands under "Build and run" (`flutter pub get`, `flutter build apk --release --target-platform android-arm64`; the APK lands in `app/build/app/outputs/flutter-apk/app-release.apk`, about a minute after the first build).
3. Check, in this order: the log prints `DM engine: cpal AAudio: ...` (the phone's output opened; if it prints an error or the app closes at start, send `adb logcat -d | tail -80`); tap pads, you should hear them; press play, the loop strip's playhead moves and the beat sounds; tap a step in the strip to toggle it; tap the BPM number, type a tempo, Set; hold two or three pads with different fingers; rotate the phone; menu, Save project, then swipe the app away and reopen it, the project should come back; menu, Export mix asks where to save the WAV; menu, Open project… picks the `.songnotes` file you saved.
4. Remove it afterwards with `adb uninstall app.songnotes.drummachine`.

### What to report back

- Touch-to-sound latency: how it feels (instant, slightly late, clearly late) when you play a beat at normal speed, on speakers or wired headphones, and say which. This app has no built-in latency counter yet. For a number, run the spike 7 tap test in [spikes/android-bridge-phone.md](spikes/android-bridge-phone.md) on the same phone (it prints a measured touch-to-sound figure); that figure decides whether the Flutter pointer path is good enough or the pad grid needs a native touch view.
- Any dropouts, clicks or crackle while the loop plays, and whether they change with the tempo or with several pads held.
- Whether several fingers play several pads, and whether a finger sliding between pads misbehaves.
- The phone model and Android version, and the `DM engine:` log line.

## What was checked

- Rust: the bridge's integration tests (`tests/api.rs`, `tests/panels.rs`) drive the API on a silent engine on Linux: bars, steps per bar, undo, typed values, add and remove pads, the pad detail and plugin chain, the timeline and pass mute and delete. The session tests cover the touch API.
- Dart: 29 widget tests with a fake backend (pads with several fingers, cancel releases, tempo and bars, steps per bar, undo, long press, the pad sheet and its plugins, Edit pads, the timeline, the collaborators slide-over, landscape, tablet, pad count, the recording delay, the lock, rotation, background release and save).
- Emulator (x86_64 debug build, headless, 3 Dec 2026, `scripts/android/run-phone.sh`, 33 checks, all passing): `cpal AAudio: Default Device (F32) at 48000 Hz`; + makes two bars; 1/8T from the list; Undo takes it back; 3 bars typed; a long press opens the sheet; a pad renamed by typing; the sheet to full height; pitch added from the list; -3 st typed, 30 held to the range with a message; preserve_length is a switch and a choice is a list; Edit pads adds a pad; a recorded pass shows on the timeline, a tap selects it (the strip says "Editing pass 1") and a second tap clears it, and a long press opens its menu, which mutes it; the clone button over bar 1 makes 4 bars and Undo takes it back; the slide-over in portrait and landscape; the lock; the tablet layouts; and the name and the added pad come back after a force stop. Earlier (2 Dec): a held pad lights, play moves the playhead, a step toggles, a typed tempo, Save and Export mix write files.
- An arm64 release APK builds.

## Not verified (m3talsmith's, on a real phone)

- Output latency and glitches on real hardware (the emulator has no audio at all, so nothing here proves sound or timing).
- Whether Flutter's pointer path is tight enough for playing pads, or a native touch view is needed. The `DrumBackend` seam keeps that change inside `pad_grid.dart`.
- Several real fingers at once (covered by widget and Rust tests, not by hardware).
- Export other than WAV on mobile (not offered: ffmpeg is never bundled), sound import (so tempo from an imported WAV, which is in the shared session code, has no screen here yet) and key rebinding (no keyboard): left to the desktop for now. Collab sessions on the phone (the slide-over only says so).
- Play Store packaging, signing and a release channel (`release.toml` keeps Android opted out).

## Look

Colours, sizes and the logo slot come from the shared SongNotes theme: see `theme.md` and `branding/README.md`.
