# Packaging and releases

Releases use the shared `weirdnet-release` tool, vendored in `scripts/weirdnet-release/` and configured in `release.toml` (pin `helpers = "0.5.1"`). `scripts/weirdnet-release/run validate` checks the configuration. **Nothing has been released**; the project is not at a shareable state yet, so every platform except Linux x86_64 is an `opt_out` with a reason (Android: in progress, P7). Use `run --pre alpha` for a first cut.

## What exists (Linux x86_64)

`scripts/dist-linux.sh` (set `CARGO_TARGET_DIR` to a scratch directory first) builds the release binary with build paths remapped and writes into `dist/`:

- `drummachine-VER-x86_64-unknown-linux-gnu.tar.gz` and `.zip`: `bin/drummachine`, `install.sh`, desktop entry, icons, LICENSE, README.
- `install.sh [PREFIX]` installs for the current user into `~/.local` (no root); `install.sh --uninstall` removes it.
- With `nfpm` on PATH (2.49.0 is what was tested), also `deb`, `rpm` and Arch `pkg.tar.zst` for `drummachine` (desktop entry and icons) and `drummachine-standalone` (binary only), from `packaging/nfpm/`. They depend on the GPUI and audio libraries and recommend `ffmpeg`.

ffmpeg is never bundled (it is optional and only for FLAC, MP3 and Opus export).

## Verified, and not

Built in an Ubuntu 24.04 container with `scripts/dist-linux-container.sh` (nfpm 2.49.0, sha256 pinned as in Bragi's release workflow, mounted from `NFPM_DIR`), then each of the six packages (`drummachine` and `drummachine-standalone` as deb, rpm and pkg.tar.zst) was installed into a throwaway container with `scripts/package-smoke.sh`: Debian stable, Fedora (latest) and Arch. In each, `drummachine --version` runs, every shared library resolves, the licence is installed, and the desktop entry validates and the icon is installed (standalone: no desktop entry). Also checked: the archives build; `install.sh` installs and removes in a temporary prefix; the release configuration validates.

A finding that matters for releases: a binary built on a host with a newer glibc than the target does not run there. The first packages, built directly on the build machine (glibc 2.44), failed on Debian stable with `GLIBC_2.43 not found`. Release builds must come from the container (glibc 2.39, so Debian stable, Ubuntu 24.04, current Fedora and Arch work; Debian 12 and Ubuntu 22.04 do not).

Not verified: aarch64, macOS, Windows or the BSDs; no signing has been done.

## Still to do before a release

- An arm64 Linux build (needs an arm64 runner), the Nix flake (`packaging/nix`), an Arch recipe for TAUR and the signing step the shared rules ask for (`.sig` per package).
- CI jobs that build the packages (`scripts/dist-linux-container.sh`) and run `scripts/package-smoke.sh` (the rules ask for install smoke tests; the scripts exist and pass locally, but no CI job runs them yet).
- Launcher icon: `branding/icon.svg` is this app's plate (ink rounded square, logo F's smooth ring, a 2x2 pad grid). `scripts/dist-linux.sh` installs it and renders the hicolor PNGs; `scripts/branding/apply-icon.sh` renders the Android legacy plates and the adaptive-icon foreground (`icon-foreground.svg`) plus an ink background. See `branding/README.md`.
- A website page and store listings are not started.

## Dependency review (platform scope)

`drummachine-core` has no platform-specific dependency (`cargo tree -p drummachine-core` shows 49 crates, `libc` the only one that varies by platform). Linux-only code (cpal with PipeWire, GPUI window code) lives in `drummachine-desktop` behind the `AudioSink` trait and `window.rs`.
