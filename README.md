# SongNotes drum machine

A drum machine for [SongNotes](https://github.com/SongNotesApp), by [Weird Brains](https://weirdbrains.com). Rust core, GPUI desktop (Linux) and a
Flutter app on Android.

Status: P2 (model, offline render, project file). Nothing is shipped yet.

## Layout

- `crates/drummachine-core`: project model, loop and timeline logic, the offline renderer and the project file. No UI. See `docs/core-model.md`.
- `crates/drummachine-desktop`: GPUI desktop shell (skeleton).
- `spikes/`: throwaway spike code, outside the workspace.
- `docs/spikes/`: spike results.

## Build

```sh
cargo build --workspace
cargo test --workspace
```

Licensed under BSD-3-Clause, see `LICENSE`.
