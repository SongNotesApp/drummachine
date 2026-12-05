# Store screenshots

Reproducible App Store and Google Play images for the drum machine. Demo data only; nothing is uploaded.

1. **Capture** (the real app through `integration_test/store_shots_test.dart`, driven by `flutter drive`):
   - `scripts/store-shots/android.sh`: headless emulator (no window, no audio, `env -i`): phone 1080x2400, plus 7 inch (1200x1920) and 10 inch (1600x2560) tablets.
   - `scripts/store-shots/ios.sh` (macOS, iOS Simulator only; no signing or team settings are touched): iPhone 17 Pro Max (6.9 inch, 1320x2868) and iPad Pro 13-inch M5 (2064x2752). `FLUTTER=~/flutter-3.50/bin/flutter`.
2. **Assemble** (`scripts/store-shots/assemble.sh`, ImageMagick): raw captures go to `store-shots/raw/`; captioned versions (headline from `captions.txt`, the capture inset on ink in the theme colours) go to `fastlane/metadata/android/en-US/images/` and `fastlane/screenshots/en-US/`, with the 512x512 `icon.png` and the 1024x500 `featureGraphic.png` (`feature-graphic.sh`, `app.conf`).
3. Run with the `OUT`, `IN_ANDROID` and `IN_IOS` environment variables to keep captures elsewhere (default `store-shots-out/`, git-ignored).
