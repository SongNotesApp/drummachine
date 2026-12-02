# Packaging and releases

Releases use the shared `weirdnet-release` tool, vendored in `scripts/weirdnet-release/` and configured in `release.toml` (pin `helpers = "0.5.1"`). `scripts/weirdnet-release/run validate` checks the configuration. **Nothing has been released**; the project is not at a shareable state yet, so every platform except Linux x86_64 is an `opt_out` with a reason (Android: in progress, P7). Use `run --pre alpha` for a first cut.

## What exists (Linux x86_64)

`scripts/dist-linux.sh` (set `CARGO_TARGET_DIR` to a scratch directory first) builds the release binary with build paths remapped and writes into `dist/`:

- `drummachine-VER-x86_64-unknown-linux-gnu.tar.gz` and `.zip`: `bin/drummachine`, `install.sh`, desktop entry, icons, LICENSE, README.
- `install.sh [PREFIX]` installs for the current user into `~/.local` (no root); `install.sh --uninstall` removes it.
- With `nfpm` on PATH, also `deb`, `rpm` and Arch `pkg.tar.zst` for `drummachine` (desktop entry and icons) and `drummachine-standalone` (binary only), from `packaging/nfpm/`. They depend on the GPUI and audio libraries and recommend `ffmpeg`.

ffmpeg is never bundled (it is optional and only for FLAC, MP3 and Opus export).

## Verified, and not

Verified on alien-blue: the archives build; `bin/drummachine --version` runs from the extracted archive; `install.sh` installs and uninstalls into a temporary prefix; `desktop-file-validate` accepts the desktop entry; the release configuration validates.

Not verified: the deb, rpm and Arch packages (nfpm is not installed here; the configs follow Bragi's), and nothing for aarch64, macOS, Windows or the BSDs.

## Still to do before a release

- An arm64 Linux build, the Nix flake (`packaging/nix`), an Arch recipe for TAUR and the signing step the shared rules ask for (`.sig` per package).
- CI jobs that build the packages and install them in a container (the rules ask for install smoke tests).
- Real icon artwork: `packaging/linux/drummachine.svg` is a placeholder.
- A website page and store listings are not started.

## Dependency review (platform scope)

`drummachine-core` has no platform-specific dependency (`cargo tree -p drummachine-core` shows 49 crates, `libc` the only one that varies by platform). Linux-only code (cpal with PipeWire, GPUI window code) lives in `drummachine-desktop` behind the `AudioSink` trait and `window.rs`.
