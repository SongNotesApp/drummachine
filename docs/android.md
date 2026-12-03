# Android app (P7)

A Flutter pad UI over the same Rust session the desktop uses. Dart holds no audio or project logic.

```
app/ (Flutter, Dart)  --flutter_rust_bridge-->  crates/drummachine-bridge  -->  drummachine-session  -->  drummachine-core + weirdnet-audio-engine (cpal AAudio)
```

## Pieces

- `crates/drummachine-bridge` (package `drummachine_bridge`, with an underscore on purpose: cargokit looks for `lib<package>.so` and cargo writes the file with underscores). The Session is not `Send`, so it lives on one control thread that polls every 20 ms; each bridge call sends a closure to that thread and waits for the reply. `src/api/mod.rs` is the only module flutter_rust_bridge scans; shared state is kept out of it (`host.rs`, `audio.rs`). Calls: start, snapshot (pads, lit pads, loop strip, transport, tempo, message), `touch_down`/`touch_up`/`release_touches` per finger, transport, tempo typed as text, step toggle, save, export (WAV only).
- `app/lib`: `backend.dart` (a `DrumBackend` interface, the real one over the bridge, a fake for widget tests), `ui/pad_grid.dart` (each pad is its own `Listener`, so a finger belongs to the pad it went down on and a cancel releases like a lift; several fingers play several pads), `ui/loop_strip.dart` (tap a step), `ui/transport.dart` (play, stop, record, undo, tempo with `-`/`+` and a typed value, a menu with save and export), `app.dart` (lifecycle: going to the background releases every pad and saves).
- `app/android`: `MainActivity.kt` loads `drummachine_bridge` and calls `nativeInit` (the JavaVM and `ndk_context` step cpal's AAudio backend needs). minSdk 26 (libaaudio). `copy-libcxx.sh` copies `libc++_shared.so` from the NDK into `android/app/src/main/jniLibs` (git-ignored) because signalsmith-stretch is C++.
- Project data lives in the app's files directory (`files/project`); an export is written to `files/mix.wav`.

## Build and run

Needs Flutter (3.50 here), the Android SDK with NDK 28.2 (`ANDROID_HOME`), and rustup. cargokit installs the Rust Android targets it needs.

```sh
export ANDROID_HOME=$HOME/Android/Sdk ANDROID_SDK_ROOT=$HOME/Android/Sdk
cd app
./copy-libcxx.sh                                   # once, after a fresh clone
flutter pub get
flutter test                                       # widget tests, no device
flutter build apk --release --target-platform android-arm64   # a phone
flutter build apk --debug --target-platform android-x64       # the emulator
adb install -r build/app/outputs/flutter-apk/app-release.apk
adb shell am start -n app.songnotes.drummachine/.MainActivity
```

After changing `crates/drummachine-bridge/src/api`, regenerate the bindings with `flutter_rust_bridge_codegen generate` (config: `app/flutter_rust_bridge.yaml`) and commit `frb_generated.rs` and `app/lib/src/rust`.

Headless emulator (no window, no audio, nothing written to the AVD): `env -i HOME=$HOME PATH=$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:/usr/bin:/bin emulator -avd Medium_Phone_API_37.0 -no-window -no-audio -read-only -no-snapshot -no-boot-anim -gpu swiftshader_indirect`, then `adb wait-for-device` and poll `sys.boot_completed`. Logcat lines tagged `flutter` carry `DM engine:` (the audio device) and `DM message:` (the status line).

## What was checked

- Rust: the bridge's integration test drives the API on a silent engine on Linux; the session tests cover the touch API.
- Dart: 12 widget tests with a fake backend (pads with several fingers, cancel releases, tempo dialog, rotation, background release and save).
- Emulator (x86_64 debug build, headless, 2 Dec 2026): the app starts and AAudio opens (`cpal AAudio: Default Device (F32) at 48000 Hz`); a held pad lights; play moves the playhead; tapping a step toggles it; a typed tempo (140) applies; Save and Export mix write files (`files/project/...`, `files/mix.wav`); the project comes back after a force stop; landscape lays out side by side. Screenshots from the run are in `~/logs/p7/` on alien-blue (not in the repo).
- An arm64 release APK builds.

## Not verified (Michael's, on a real phone)

- Output latency and glitches on real hardware (the emulator has no audio at all, so nothing here proves sound or timing).
- Whether Flutter's pointer path is tight enough for playing pads, or a native touch view is needed. The `DrumBackend` seam keeps that change inside `pad_grid.dart`.
- Several real fingers at once (covered by widget and Rust tests, not by hardware).
- Export other than WAV on mobile (not offered: ffmpeg is never bundled), sound import, plugin panels, key rebinding (no keyboard), the pass list and the timeline view: left to the desktop for now.
- Play Store packaging, signing and a release channel (`release.toml` keeps Android opted out).
