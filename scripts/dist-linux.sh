#!/usr/bin/env bash
# Release build of the Linux desktop app and its packages, into dist/ (git-ignored):
#   drummachine-VER-ARCH-unknown-linux-gnu.tar.gz and .zip: bin/drummachine, install.sh (user-level, no root),
#   share/ (desktop entry, icons), LICENSE, README.md
#   deb, rpm and Arch pkg.tar.zst as `drummachine` (desktop entry and icons) and `drummachine-standalone` (the binary only),
#   made with nfpm (packaging/nfpm/) when nfpm is on PATH; without it only the archives are made.
# ffmpeg (FLAC, MP3, Opus export) is never bundled: the packages recommend the distro's, the archives use the one on PATH
# or DRUMMACHINE_FFMPEG.
# Set CARGO_TARGET_DIR to a scratch directory outside the checkout first (AGENTS.md). Build paths are remapped so no
# build-machine path ends up in the binary.
set -euo pipefail
cd "$(dirname "$0")/.."
root=$(pwd)
ver=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p}' Cargo.toml | head -1)
[ -n "$ver" ] || { echo "no workspace version in Cargo.toml" >&2; exit 1; }
arch=$(uname -m)
target_dir=${CARGO_TARGET_DIR:-$root/target}
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$root=/build/drummachine --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo --remap-path-prefix=$HOME=/home/user"
prefix_maps="-ffile-prefix-map=$target_dir=/target -ffile-prefix-map=$root=/build/drummachine -ffile-prefix-map=${CARGO_HOME:-$HOME/.cargo}=/cargo -ffile-prefix-map=$HOME=/home/user"
export CFLAGS="${CFLAGS:-} $prefix_maps" CXXFLAGS="${CXXFLAGS:-} $prefix_maps"
cargo build --release --locked -p drummachine-desktop

name="drummachine-$ver-$arch-unknown-linux-gnu"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
b="$stage/$name"
install -Dm755 "$target_dir/release/drummachine-desktop" "$b/bin/drummachine"
install -Dm755 packaging/linux/install.sh "$b/install.sh"
install -Dm644 packaging/linux/drummachine.desktop "$b/share/applications/drummachine.desktop"
install -Dm644 packaging/linux/drummachine-mime.xml "$b/share/mime/packages/drummachine.xml"
install -Dm644 branding/icon.svg "$b/share/icons/hicolor/scalable/apps/drummachine.svg"
if command -v rsvg-convert >/dev/null; then
  for s in 48 128 256; do
    mkdir -p "$b/share/icons/hicolor/${s}x${s}/apps"
    rsvg-convert -w "$s" -h "$s" branding/icon.svg -o "$b/share/icons/hicolor/${s}x${s}/apps/drummachine.png"
  done
else
  echo "rsvg-convert not found: the archive carries the scalable icon only" >&2
fi
install -Dm644 LICENSE "$b/LICENSE"
install -Dm644 README.md "$b/README.md"
mkdir -p dist
rm -f "dist/$name.tar.gz" "dist/$name.zip"
tar -C "$stage" --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
( cd "$stage" && zip -qr "$root/dist/$name.zip" "$name" )

if command -v nfpm >/dev/null; then
  export DRUMMACHINE_VERSION="$ver" DRUMMACHINE_BUNDLE="$b"
  case "$arch" in x86_64) export DRUMMACHINE_ARCH=amd64 ;; aarch64) export DRUMMACHINE_ARCH=arm64 ;; *) echo "unknown arch $arch" >&2; exit 1 ;; esac
  for cfg in drummachine drummachine-standalone; do
    # Expand ${DRUMMACHINE_*} here so nothing depends on which fields nfpm expands itself.
    envsubst '${DRUMMACHINE_VERSION} ${DRUMMACHINE_ARCH} ${DRUMMACHINE_BUNDLE}' < "packaging/nfpm/$cfg.yaml" > "$stage/$cfg.yaml"
    for p in deb rpm archlinux; do
      nfpm package --config "$stage/$cfg.yaml" --packager "$p" --target dist/
    done
  done
else
  echo "nfpm not found: archives only (no deb, rpm or pkg.tar.zst)" >&2
fi
ls -l dist/
