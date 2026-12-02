# Drum machine agents

The collective `AGENTS.md` in `WeirdBrains/agent-rules` is mandatory for this project and wins on conflict. Read it first. This file only adds
drum machine rules.

- The plan lives in two Pages: "SongNotes drum machine: development plan" and "SongNotes collab app: plan". Keep decisions there in step with the code.
- `drummachine-core` holds all behaviour and has no UI and no platform code. `drummachine-desktop` (GPUI) is a thin shell that dispatches the same
  named actions as menus and hot keys. Platform code lives only behind the `AudioSink` trait, the window-controls module and cfg gates.
- Platforms for now: Linux (Wayland first) and Android. Other platforms wait for the shareable milestone; avoid hard blockers by habit, never claim
  untested platforms work.
- Rust edition 2024, `rust-version` 1.99, licence BSD-3-Clause, copyright Weird Brains LLC.
- Desktop windows are chromeless with in-app controls (close only under tiling window managers).
- Never open a window on the live desktop. GUI runs happen only in Xvfb with `env -i`, a private `XDG_RUNTIME_DIR` and no inherited `DISPLAY` or
  `WAYLAND_DISPLAY`; check `/proc/<pid>/environ` first. No screenshots of a live session.
- Use published `weirdnet-*` crates as they are. Never modify a `weirdnet-*` crate from this repo; write a proposal in `docs/proposals/` instead.
- Spike code lives under `spikes/` (each spike is its own workspace, excluded from the main one) and never ships. Results go in `docs/spikes/`.
- On the dev box build with `CARGO_TARGET_DIR` on a scratch disk and clean `target/` afterwards.
- Before committing: `cargo fmt --check`, `cargo build`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- Keep `HANDOFF.md` current: a dated entry for each finished part, newest first, in the same push.
