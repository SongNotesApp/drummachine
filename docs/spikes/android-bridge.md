# Spike 2 (and spike 7): the engine on Android through flutter_rust_bridge

Date: 2 Dec 2026. Code: [spikes/android-bridge](../../spikes/android-bridge). Data: [data/android-bridge-emulator-run.txt](data/android-bridge-emulator-run.txt).

## Verdicts

| Spike | Result |
| --- | --- |
| 2. Engine through the bridge on Android | **PASS on an emulator, with five build facts that the real app must carry.** A Flutter app started the Rust engine through flutter_rust_bridge 2.13.0. cpal's AAudio host opened the default output and ran 660 callbacks in 12 s with no xruns, in the same code as the desktop path. signalsmith-stretch (C++) cross-compiled with the NDK and ran. **Not verified on a real phone**, so no latency number here is a target-device figure. |
| 7. Touch-to-sound on a real phone | **BLOCKED.** No Android phone is connected (`adb devices` showed nothing before I started the emulator). Needs a phone on USB with debugging on, or Michael to run the spike. |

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

## Needs a decision

A phone for spikes 2 (real device) and 7. Either connect one to alien-blue with USB debugging, or Michael runs `spikes/android-bridge` on his phone and sends the logcat lines.
