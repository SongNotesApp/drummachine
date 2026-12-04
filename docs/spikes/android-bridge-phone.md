# Run spikes 2 and 7 on your phone

About 15 minutes, once. You need an Android phone (Android 8.0 or newer), a USB cable, and the build machine. Nothing is installed on the phone except one
test app, and you can remove it afterwards. Nothing is sent anywhere: the app prints numbers to the phone's log and you read them over USB.

What the two spikes decide (details in [android-bridge.md](android-bridge.md)):

- **Spike 2, the engine on a real phone:** does the Rust audio engine (cpal, through Android's AAudio) start, run without glitches, and do the C++ time-stretch code and the
  bridge work on a phone's CPU. It passed on an emulator; this is the real device.
- **Spike 7, touch to sound:** how long from your finger touching a pad to the click leaving the audio stream, when the touch is read in Flutter and sent to Rust. If it is
  too slow, the plan falls back to a native touch view for the pad grid.

## What is already done

- The app is built for 64-bit phones (arm64) as a release build: `spikes/android-bridge/bridge_app/build/app/outputs/flutter-apk/app-release.apk` (19.6 MB, SHA-1 `c3a958980669021892213518b7913b4e4ef8e88e`).
  If that file is gone (the `build` folder is rebuildable output), the "Rebuild" section makes it again in about a minute.
- The tap path was run end to end on the headless emulator: 21 taps from `adb shell input tap`, every one reported ([data](data/android-bridge-emulator-taps.txt)).
  The emulator's audio device is virtual, so those numbers say nothing about a phone. They show the app and the reporting work.

## 1. Put the phone in developer mode (once)

1. Settings, About phone, tap **Build number** seven times (it may ask for your screen lock).
2. Settings, System, Developer options, turn on **USB debugging**.
3. Plug the phone into the build machine. When the phone asks "Allow USB debugging?", tick "Always allow from this computer" and allow.
4. On the build machine: `adb devices`. You want your phone's serial with the word `device` after it. If it says `unauthorized`, look at the phone for the prompt. If the list is empty, try another cable or set the USB mode on the phone to File transfer.

## 2. Install and run

```sh
cd ~/Projects/SongNotesApp/drummachine/spikes/android-bridge/bridge_app
adb install -r build/app/outputs/flutter-apk/app-release.apk
adb logcat -c
adb shell am start -n com.example.bridge_app/.MainActivity
adb logcat -s flutter:I | grep SPIKE        # leave this running, Ctrl-C when you are done
```

The app opens with a log on top and a big orange **TAP** pad at the bottom. For the first 12 seconds it prints engine stats once a second (spike 2). The pad works the whole time.

## 3. Spike 2: what to look for (first 15 seconds)

You should see, in order:

```
SPIKE start (buffer=0): running on "<some device name>", took <n> ms
SPIKE stretch: signalsmith 1 s tone, 1.25x and +5 semitones: <n> ms per run, ...
SPIKE stats t=1s ... callbacks=<n> frames=<a>..<b> interval mean=<ms> max=<ms> playback-latency=<ms> xruns=0   (twelve of these)
```

| Spike 2 passes if | Why |
| --- | --- |
| `running on` and no `stream error` | cpal's AAudio host opened the phone's output (including the Android context step). |
| `callbacks` grows every second (hundreds by t=12s) and `xruns=0` | The audio callback is being called steadily with no underruns. |
| `stretch:` prints, ideally under 30 ms per run | A second of audio stretched and pitch-shifted by the C++ library. The release build on a phone should be several times faster than the 119 ms the emulator's debug build took. |

Fails if the app closes at start (send `adb logcat -d | tail -80`), prints `no default output device`, or `xruns` climbs.

## 4. Spike 7: the tap test

Hold the phone as you would to play. Tap the **TAP** pad about 30 times, at the speed you would play a beat (not all at once, and not one every few seconds). You hear a short click for every tap.
Listen for the click feeling instant or late, because that is the real test; the numbers back it up.

Each tap prints one line:

```
SPIKE tap #12 touch->bridge=3.1 bridge->callback=7.4 callback->device=18.0 total~28.5 ms
```

| Part | What it is |
| --- | --- |
| `touch->bridge` | From the touch event's own timestamp to the Rust call: Android input dispatch, Flutter's engine, the Dart handler and the bridge call (synchronous, atomics only). |
| `bridge->callback` | From the Rust call to the audio callback that wrote the click: up to one buffer, so it varies from tap to tap. |
| `callback->device` | cpal's estimate of the time from that callback to the sample leaving the device (the stream's output latency). |
| `total~` | The sum: an estimate of touch-to-sound **in software**. |

After every 10 taps a `SUMMARY` line gives the median, the 90th percentile and the maximum of `total~`.

What `total~` does not include: the touch panel's own scan delay before Android stamps the event (typically a few milliseconds up to about 16) and the speaker or headphone path after the device.
So the felt latency is somewhat higher than `total~`. If `touch->bridge` is negative or over 500 ms the line says so: Flutter's clock on that phone is not comparable, and only the other two parts count.

How to read the result (the plan's rule of thumb is that pads feel bad above roughly 20 to 30 ms, not a measured fact):

| Median `total~` | Meaning |
| --- | --- |
| up to about 30 ms | The Flutter pointer path is good enough. Keep it. |
| 30 to 50 ms | Borderline. Try a fixed small buffer (below). If still above 30, the native touch view comes into the plan. |
| above 50 ms | Too slow on this phone. The native touch view for the pad grid becomes the plan. |

Only the Flutter path is measured here. The native touch view is not built; it is only needed if this number is bad.

### Try a fixed buffer (optional, 5 minutes)

The default lets the phone choose its buffer. Phones with a low-latency path usually have a "burst" of 96 to 240 frames. Build with a fixed size and run the tap test again:

```sh
cd ~/Projects/SongNotesApp/drummachine/spikes/android-bridge/bridge_app
flutter build apk --release --target-platform android-arm64 --dart-define=BUF=192
adb install -r build/app/outputs/flutter-apk/app-release.apk       # then start it and tap again, as in section 2
```

Try 96, 192 and 384 if you like. If a size is not accepted the start line shows an error instead of `running on`, which is also a result worth sending.

## 5. What to send back

```sh
adb shell getprop ro.product.model; adb shell getprop ro.build.version.release
adb shell pm has-feature android.hardware.audio.low_latency; adb shell pm has-feature android.hardware.audio.pro
adb logcat -d -s flutter:I | grep SPIKE > ~/phone-run.txt       # the whole run, up to the log buffer's size
```

Send the model and Android version, `~/phone-run.txt` (or just the `start`, `stretch`, `stats t=12s` and `SUMMARY` lines), which buffer setting each run used, and a sentence on how the taps felt (instant, a little late, clearly late).

When done: `adb uninstall com.example.bridge_app`.

## Rebuild (only if the APK is missing or the code changed)

```sh
cd ~/Projects/SongNotesApp/drummachine/spikes/android-bridge
./copy-libcxx.sh                       # libc++_shared.so for the C++ stretch code, from the NDK
cd bridge_app
flutter_rust_bridge_codegen generate   # only after changing the Rust API in rust/src/api
flutter build apk --release --target-platform android-arm64
```

- A 32-bit phone (rare now) needs `--target-platform android-arm`.
- The first build on a machine downloads Gradle and the Rust Android targets (cargokit installs them itself), so it takes longer.
- Needs NDK 28.2 under `~/Android/Sdk/ndk` (Flutter's choice) and Flutter 3.50 on the PATH, both already on the build machine.
- Release builds are signed with the debug key, which is fine for sideloading a test app.
