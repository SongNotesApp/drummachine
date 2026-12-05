# SongNotes drum machine

A drum machine for [SongNotes](https://songnotes.weirdbrains.com), by [Weird Brains](https://weirdbrains.com): play pads with the keyboard, record loops and layer passes, edit steps, and export the song. A GPUI desktop app for Linux and a Flutter phone app for Android, over one Rust core.

![SongNotes drummachine](docs/screenshots/02-playing.png)

More screenshots (taken in a virtual display with demo data) are in [docs/screenshots](docs/screenshots).

Homepage: <https://songnotes.weirdbrains.com>

## Install

Download from the [latest release](https://github.com/SongNotesApp/drummachine/releases/latest). Each release has a `SHA256SUMS` file and a gpg signature (`.sig`) next to each package, made with the Weird Brains package key `E05FF9A93D096A3B2EC58E59EBB13A175E6D2B42`: `gpg --verify FILE.sig FILE`.

- **Debian, Ubuntu:** `sudo apt install ./drummachine_VERSION-1_amd64.deb`
- **Fedora, Red Hat:** `sudo dnf install ./drummachine-VERSION-1.x86_64.rpm`
- **Arch:** `drummachine-bin` from [TAUR](https://pkg.taur.weirdbrains.com): `yay --aururl https://pkg.taur.weirdbrains.com --aurrpcurl 'https://pkg.taur.weirdbrains.com/rpc?' -S drummachine-bin`, or `sudo pacman -U drummachine-VERSION-1-x86_64.pkg.tar.zst`
- **Nix:** `nix run github:SongNotesApp/drummachine`
- **Any Linux, no root:** unpack `drummachine-VERSION-x86_64-unknown-linux-gnu.tar.gz` and run `./install.sh` (installs under `~/.local`; `./install.sh --uninstall` removes it).
- **Windows (x86_64):** unzip `drummachine-VERSION-x86_64-pc-windows-msvc.zip` and run `drummachine.exe`, or download the standalone `.exe`. The exe is not code-signed, so SmartScreen asks the first time (More info, Run anyway).
- **macOS (Apple Silicon):** open `drummachine-VERSION-aarch64-apple-darwin.dmg` and drag the app to Applications (the zip and tar.gz hold the same app). The app is signed with a Developer ID and notarized by Apple, so it opens normally.

Each Linux package comes in two forms: `drummachine` (with the desktop entry and icons) and `drummachine-standalone` (the binary only). The binary is `drummachine`.

**Android:** download `drummachine-VERSION-android-arm64-v8a.apk` (phones) or `-x86_64.apk` (emulators) from the release and install it (allow installs from your browser or file manager). The apk is signed with the SongNotes release key; each release's `SHA256SUMS` lists its checksum.

## Layout

- `crates/drummachine-core`: project model, loop and timeline logic, the offline renderer, the starter kit and the project file. No UI. See `docs/core-model.md`.
- `crates/drummachine-session`: the session shared by both shells: live project, hot keys, recording, passes, editing, files and export.
- `crates/drummachine-desktop`: the GPUI desktop shell. See `docs/desktop.md`.
- `crates/drummachine-bridge`: the Rust side of the Android app (flutter_rust_bridge). See `docs/android.md`.
- `app/`: the Flutter Android app.
- `scripts/virtual`: GUI checks that run only in a virtual display.

## Run from source

```sh
cargo run -p drummachine-desktop            # the starter kit
cargo run -p drummachine-desktop -- --project DIR
```

## Build

```sh
cargo build --workspace
cargo test --workspace
```

Packaging and releases: [docs/packaging.md](docs/packaging.md).

Licensed under BSD-3-Clause, copyright Weird Brains LLC. See `LICENSE`.
