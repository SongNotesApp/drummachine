# Spike 2 (and spike 7): the engine on Android through flutter_rust_bridge

Date: 2 Dec 2026. Code: [spikes/android-bridge](../../spikes/android-bridge). Data: [data/android-bridge-emulator-run.txt](data/android-bridge-emulator-run.txt).

## Verdicts

| Spike | Result |
| --- | --- |
| 2. Engine through the bridge on Android | **PASS on an emulator, with five build facts that the real app must carry.** A Flutter app started the Rust engine through flutter_rust_bridge 2.13.0. cpal's AAudio host opened the default output and ran 660 callbacks in 12 s with no xruns, in the same code as the desktop path. signalsmith-stretch (C++) cross-compiled with the NDK and ran. **Not verified on a real phone**, so no latency number here is a target-device figure. |
| 7. Touch-to-sound on a real phone | **READY FOR M3TALSMITH'S PHONE (decided 2 Dec: he runs it).** The app now has a tap pad that reports where each tap's time went, and an arm64 release APK builds. Steps: [android-bridge-phone.md](android-bridge-phone.md). Before that it was **BLOCKED**: No Android phone is connected (`adb devices` showed nothing before I started the emulator). Needs a phone on USB with debugging on, or m3talsmith to run the spike. |

## What ran

Flutter 3.50.0, NDK 28.2, the x86_64 emulator image for Android 37 (`Medium_Phone_API_37.0`) with KVM, run with `-no-window -no-audio -read-only -no-snapshot` and `env -i`.
Dart called `startEngine`, `stretchProbe` and `engineStats` over the bridge, and printed to logcat once a second ([data](data/android-bridge-emulator-run.txt)).

- **Start:** the stream was running 329 ms after the call, on "Default Device".
- **Callbacks:** 660 in 12 s with 0 xruns. Callback sizes varied from 8 to 2180 frames and the mean interval was 25.7 ms (max 67.8 ms), and cpal reported about 130 to 170 ms of playback latency.
  These describe the emulator's virtual audio device with `-no-audio`, not a phone, and say nothing about phone latency.
- **signalsmith-stretch:** 93 ms to stretch and pitch-shift 1 s of audio on the emulator. That is a **debug** build (cargokit's debug profile) on an emulated CPU, so it is only evidence that the C++ builds, links and runs.

## What the real app has to carry (found by failing)

1. **minSdk 26.** cpal's AAudio host links `libaaudio`, which the NDK sysroot only has from API 26. With Flutter's default minSdk (24) the link failed with `unable to find library -laaudio`. The drum machine on Android is Android 8.0 or newer.
2. **The JavaVM context step is needed in a Flutter app, and nothing does it for you.** cpal's AAudio host reads `ndk_context` (for the device list through JNI). `MainActivity` calls `System.loadLibrary` and a native `nativeInit(Context)`, which stores the JavaVM and a global reference to the Context with `ndk_context::initialize_android_context`
   (about 15 lines in `lib.rs`, using the raw `jni-sys` types). The run worked with it; I did not run without it, so "needed" is from cpal's source, not from a failing run.
3. **C++ needs `libc++_shared.so` in the APK.** Without it the app crashed at start with `library "libc++_shared.so" not found`. `copy-libcxx.sh` copies it from the NDK into `jniLibs`. (Setting `CXXSTDLIB=c++_static` for the build is an alternative, not tried.)
4. **Keep the engine's shared state out of the bridge's API module.** flutter_rust_bridge scans `api` and turned a private struct into a broken opaque type. The spike keeps it in a separate module.
5. **cargokit installs Rust targets on its own.** The first `flutter build` ran `rustup target add i686-linux-android` without asking (even for `--target-platform android-x64`). I removed that target again afterwards. CI and the agent rules should list the targets the build needs.

Also: flutter_rust_bridge's template creates iOS, macOS, Windows, web and Linux folders. I pruned them. The release builds (arm64, optimised) were not made.

## Not tested

- A real phone: audio latency, callback sizes (Oboe-style low-latency path), touch-to-sound with Flutter pointer events against a native touch view (spike 7).
- An arm64 build and an optimised build (signalsmith speed, binary size). Running without the JavaVM step. Background and foreground-service behaviour.

## Update, later on 2 Dec: phone run prepared

- m3talsmith will run spikes 2 and 7 on his phone. [android-bridge-phone.md](android-bridge-phone.md) has the steps, what each line means, and what to send back.
- The app got a **TAP** pad (spike 7): a touch calls Rust synchronously, the audio callback writes a 2 ms click at the start of its next buffer, and each tap logs touch to bridge, bridge to callback, and callback to device, with a summary every 10 taps.
- Built for the first time: an **arm64 release** APK (19.6 MB; `librust_lib_bridge_app.so` 1.06 MB, which includes signalsmith) with `flutter build apk --release --target-platform android-arm64`, in about 42 s on the build machine. This closes the "arm64 build and an optimised build" gap in *Not tested*; its speed and latency on a phone are still unmeasured.
- The tap path on the headless emulator: 21 of 21 taps reported, Flutter's touch clock is comparable to Rust's (touch to bridge 1.2 to 2.1 ms after the first tap, which took 28 ms while the code warmed up). The emulator's virtual output latency is 113 to 136 ms, so its totals (118 to 172 ms) are not a phone figure. [data](data/android-bridge-emulator-taps.txt).

## Needs a decision

Nothing for me to decide: m3talsmith runs the phone test (answered). After his numbers: keep the Flutter pointer path for pads, or build the native touch view.
