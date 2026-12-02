# Handoff

Running notes, newest first.

## 2026-12-02: repo scaffold and the P0 spikes

- What changed: the repo (private, SongNotesApp/drummachine) with a Cargo workspace (`drummachine-core`, `drummachine-desktop` skeletons), LICENSE (BSD-3-Clause, Weird Brains LLC), AGENTS.md pointer to WeirdBrains/agent-rules, README and a CI skeleton. Spikes live in `spikes/` (each its own workspace, not in the main one) and results in `docs/spikes/`: E presence directory and DM sync, 1 cpal engine, 3 stretch backends, 5 and 6 GPUI hotkeys and chromeless window, 2 Android bridge. One proposal in `docs/proposals/weirdnet-relay-presence.md`.
- Commits: 1414f92 (LICENSE, AGENTS.md, README), 0e23743 (workspace), 217493e (CI), f4a7c3f and 61d7387 (spike E), 8f20d3a (spike 1), 8d2a04e and 5b26d03 (spike 3), 90b98aa and a1b930e (spikes 5 and 6), 5bbeef4 (spike 2), then this file.
- Checks: each spike ran and its numbers are in `docs/spikes/data`. GUI runs only in Xvfb or a private headless weston, with `env -i` and a private runtime dir. Audio only on a private PipeWire null sink or a headless emulator (`-no-audio`).
- Not tested: spike 7 (touch-to-sound on a real phone, no phone connected), optional spike 4 (kira), listening tests for the stretch backends, chromeless on Hyprland and on a real Wayland compositor, X11 client-side decorations (no compositor installed), real audio hardware, an arm64 or release Android build. CI has not run on GitHub.
- Left: see `Needs a decision` at the end of each doc in `docs/spikes/`.
- Next: decisions on the GPUI source (crates.io or the Zed pin), the relay presence module, a phone for spike 7, and a listen of `docs/spikes/data/stretch-audio`; then the P1 engine phase.
