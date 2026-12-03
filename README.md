# SongNotes drum machine

A drum machine for [SongNotes](https://github.com/SongNotesApp), by [Weird Brains](https://weirdbrains.com). Rust core, GPUI desktop (Linux) and a
Flutter app on Android.

Status: P7 (the Android app: a Flutter pad UI over the same session, run on an emulator; real-phone checks are still to do) and P8 (FLAC, MP3 and Opus export, a typed tempo, a resizable loop strip and verified Linux packages), on top of P5: live engine, desktop app with recording, passes, timeline, steps, sounds, plugins, follow tempo, project files and key rebinding. Nothing is shipped yet.

## Layout

- `crates/drummachine-core`: project model, loop and timeline logic, the offline renderer, the live wrapper (`live`), the starter kit and the project file. No UI. See `docs/core-model.md`.
- `crates/drummachine-session`: the session shared by the shells: live project, hot keys, recording, passes, editing, files and export, with no window or audio device.
- `crates/drummachine-desktop`: the GPUI desktop shell: a chromeless window with a pad grid, hot keys, mouse pads and a play control. See `docs/desktop.md`.
- `crates/drummachine-bridge`: the Rust side of the Android app (flutter_rust_bridge): a thin command and snapshot API over the session. See `docs/android.md`.
- `app/`: the Flutter Android app (pad grid, loop strip, transport).
- `spikes/`: throwaway spike code, outside the workspace.
- `docs/spikes/`: spike results.

## Run

```sh
cargo run -p drummachine-desktop            # the starter kit
cargo run -p drummachine-desktop -- --project DIR
```

To try it without a live session, `scripts/virtual/run-app.sh OUT_DIR` runs it in a virtual display with a private PipeWire (see `docs/desktop.md`).

## Build

```sh
cargo build --workspace
cargo test --workspace
```

Licensed under BSD-3-Clause, see `LICENSE`.
