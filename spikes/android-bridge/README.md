# Spike 2: the Rust engine inside an Android app through flutter_rust_bridge

Throwaway. Result: [docs/spikes/android-bridge.md](../../docs/spikes/android-bridge.md).

`bridge_app` came from `flutter_rust_bridge_codegen create` (2.13.0), pruned to Android. The Rust crate (`bridge_app/rust`) starts a cpal output
stream on the default device and counts callbacks, and runs a signalsmith-stretch probe. `MainActivity.kt` loads the library and passes the
Context to Rust (`lib.rs`, the JavaVM context step).

```sh
./copy-libcxx.sh                 # libc++_shared.so from the NDK into jniLibs (signalsmith is C++)
cd bridge_app
flutter_rust_bridge_codegen generate
flutter build apk --debug --target-platform android-x64     # emulator; cargokit also adds the i686 rust target if missing
adb install -r build/app/outputs/flutter-apk/app-debug.apk && adb shell am start -n com.example.bridge_app/.MainActivity
adb logcat -s flutter:I | grep SPIKE
```

The emulator was run headless (`-no-window -no-audio -read-only -no-snapshot`), with `env -i`. Nothing was shown or played on the live desktop.

Spike 7 (touch to sound) is in the same app: a **TAP** pad that prints where each tap's time went. Steps for a real phone: [docs/spikes/android-bridge-phone.md](../../docs/spikes/android-bridge-phone.md).
For the phone: `flutter build apk --release --target-platform android-arm64`.
