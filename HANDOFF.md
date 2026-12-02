# Handoff

Running notes, newest first.

## 2026-12-02: P2, the model, the offline render and the project file

- What changed:
  - `weirdnet-audio-engine` 0.2.0 (released from its own repo) adds `Scene` and `SceneRenderer`: one mixer for a device callback and an export.
  - `drummachine-core` gained `model` (Project, Instrument, PatternKey, Loop, Pass, Timeline), `time` (960 ticks a beat, Tempo), `quantize`, `content` (BLAKE3 store), `file` (a folder with `project.json` and `audio/`) and `render` (loop, pass, timeline or one key, with cut, keep and wrap tails; WAV 16, 24 or float). Pads, steps, tempo and trigger are per project and independent. How it fits: `docs/core-model.md`.
  - A project renders to a byte-stable golden WAV (`tests/golden/`), and a save and load round trip gives back the same project and audio.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 61 unit tests (25 are the hotkeys), 4 golden, 13 render, 1 integration. The golden WAV does not use `sin` or `powf`, so it should hold on other platforms; it ran on Linux only.
- Not tested: the golden bytes on macOS or Windows (CI here is Linux), loops longer than a few minutes, and large sounds.
- Left: live looping, press-to-play and a window (P3).
- Next: P3, the real-time engine in `weirdnet-audio-engine` (transport, queues, scene swap, monitor bus) and a GPUI window with pads.

## 2026-12-02: P1 crates released, `incubator/` removed

- What changed (Michael's go-ahead, with the collective rules followed):
  - `weirdnet-dsp` 0.1.0 and 0.1.1, `weirdnet-audio-plugin` 0.1.0 and `weirdnet-audio-engine` 0.1.0 are public repositories under WeirdBrains, on crates.io; the f32 `Waveform` is `weirdnet_media::waveform` in `weirdnet-media` 0.2.0. Each repo has CI (Linux, macOS, Windows), `HANDOFF.md`, a changelog and the vendored `weirdnet-release`. `weirdnet-media` also moved from the Python release script to the Rust one.
  - This repo now pins the published versions (`weirdnet-media` 0.2.0, `weirdnet-audio-plugin` 0.1.0, `weirdnet-audio-engine` 0.1.0) and `incubator/` is deleted. `crates/drummachine-core/tests/weirdnet_audio.rs` mixes, runs a plugin chain, plays on a manual sink and reads the WAV back, with the released crates. `docs/proposals/weirdnet-media-waveform.md` is marked done.
  - GPUI stays on the Zed pin `703b5ac3`.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 26 tests here (25 hotkeys and the integration test). The 144 from before (146 with cpal) moved with the code: 22 + 1 doc (dsp), 42 + 1 doc (media waveform), 36 + 2 + 1 doc (plugin), 16 + 1 + 1 doc, 18 + 1 + 1 doc with `cpal` (engine). The two ignored device tests passed again in the engine repo through its `scripts/private-pipewire.sh` (private PipeWire, null sink). Every repo's CI was green on Linux, macOS and Windows before its release.
- Not tested: as before (Hyprland, phone spikes 2 and 7, real audio hardware, the Android compile of the engine crates); this repo does not enable the engine's `cpal` feature yet (the desktop crate does not use the engine until P2).
- Left: the Hyprland check, the phone numbers and the stretch WAVs to listen to.
- Next: P2, the model and offline render on the released `weirdnet-audio-engine` and `weirdnet-media`.

## 2026-12-02: Michael's decisions applied and phase P1

- What changed:
  - GPUI is pinned to Zed rev `703b5ac3f4ffe1e87a073123ae56e22f72f095c4` (Morph, Bragi and Cortex's), replacing crates.io 0.2.2 and the libc/mio pins (`spikes/gpui-window`, `docs/spikes/gpui-window.md`).
  - Relay presence proposal rewritten to the decided option, a `[presence]` module in weirdnet-relay (`docs/proposals/weirdnet-relay-presence.md`). Local only, nothing pushed to a WeirdBrains repo.
  - Hotkey module with the stuck-key rule (`drummachine-core/src/hotkeys.rs`): release on focus loss and on modifier change, repeat suppression, Escape panic. 25 tests.
  - Spikes 5 and 6 finished in virtual displays: X11 client-side decorations under xfwm4 (openbox does not advertise `_GTK_FRAME_EXTENTS`), Wayland under headless labwc with lavapipe. Hyprland itself is untested.
  - P1 as incubating crates in `incubator/` (this repo may not modify or push `weirdnet-*` crates): `weirdnet-dsp`, `weirdnet-waveform` (f32 `Waveform`, ops, mix, `Pcm` and WAV I/O), `weirdnet-audio-plugin` (Plugin trait, typed params, registry, chain, BLAKE3 cache key, gain, levels, frequencies, `examples/apply_chain.rs`), `weirdnet-audio-engine` (`AudioSink`, `ManualSink`, `WaveformPlayer`, `CpalSink` behind the `cpal` feature). Upstream change described in `docs/proposals/weirdnet-media-waveform.md`.
  - Spike 7 tap pad in the android-bridge app, an arm64 release APK, and phone instructions for spikes 2 and 7 in `docs/spikes/android-bridge-phone.md`.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 144 tests (146 with the cpal feature). Three ignored device tests (`tests/cpal_private.rs`) passed on a private PipeWire with a null sink (`incubator/weirdnet-audio-engine/scripts/private-pipewire.sh`): one second of audio took 996 ms, 47 callbacks, no xruns, through both the ALSA path and cpal's native PipeWire host. A counting-allocator test shows the player's render path does not allocate. The engine crates compile for `x86_64-linux-android` with cpal's AAudio host. The tap path ran 21 of 21 taps on the headless emulator.
- Incident, 2 Dec: the first headless labwc run inherited `WAYLAND_DISPLAY` and its virtual-pointer helper sent input to the live Hyprland session. Fixed: every GUI and input tool now runs under `env -i` with a private runtime dir, and the helper refuses to run unless `XDG_RUNTIME_DIR` is a private `/tmp/dm-wl.*` directory. Details in `docs/spikes/gpui-window.md`.
- Not tested: Hyprland, spikes 2 and 7 on a real phone (Michael runs them), `aarch64-linux-android` compile of the engine crates (the NDK clang is not on PATH for that check; the app's own arm64 build does link cpal), latency on the Zed-pinned GPUI (numbers in the spike doc predate the pin), real audio hardware, CI on GitHub.
- Left: Michael's call on extracting the incubator crates to `weirdnet-*` repos and `Waveform` into weirdnet-media; the Hyprland check; the phone numbers; the stretch WAVs to listen to.
- Next: P2, the model and offline render (`drummachine-core` Project, Instrument, PatternKey, Loop, Timeline, Tempo; offline renderer on `weirdnet-audio-engine`; WAV export; a golden WAV that is byte-stable).

## 2026-12-02: repo scaffold and the P0 spikes

- What changed: the repo (private, SongNotesApp/drummachine) with a Cargo workspace (`drummachine-core`, `drummachine-desktop` skeletons), LICENSE (BSD-3-Clause, Weird Brains LLC), AGENTS.md pointer to WeirdBrains/agent-rules, README and a CI skeleton. Spikes live in `spikes/` (each its own workspace, not in the main one) and results in `docs/spikes/`: E presence directory and DM sync, 1 cpal engine, 3 stretch backends, 5 and 6 GPUI hotkeys and chromeless window, 2 Android bridge. One proposal in `docs/proposals/weirdnet-relay-presence.md`.
- Commits: 1414f92 (LICENSE, AGENTS.md, README), 0e23743 (workspace), 217493e (CI), f4a7c3f and 61d7387 (spike E), 8f20d3a (spike 1), 8d2a04e and 5b26d03 (spike 3), 90b98aa and a1b930e (spikes 5 and 6), 5bbeef4 (spike 2), then this file.
- Checks: each spike ran and its numbers are in `docs/spikes/data`. GUI runs only in Xvfb or a private headless weston, with `env -i` and a private runtime dir. Audio only on a private PipeWire null sink or a headless emulator (`-no-audio`).
- Not tested: spike 7 (touch-to-sound on a real phone, no phone connected), optional spike 4 (kira), listening tests for the stretch backends, chromeless on Hyprland and on a real Wayland compositor, X11 client-side decorations (no compositor installed), real audio hardware, an arm64 or release Android build. CI has not run on GitHub.
- Left: see `Needs a decision` at the end of each doc in `docs/spikes/`.
- Next: decisions on the GPUI source (crates.io or the Zed pin), the relay presence module, a phone for spike 7, and a listen of `docs/spikes/data/stretch-audio`; then the P1 engine phase.
