#!/bin/sh
# Installs the drum machine for the current user (no root): ./install.sh [PREFIX], default ~/.local.
# ./install.sh --uninstall [PREFIX] removes what it installed. FLAC, MP3 and Opus export need ffmpeg on PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
remove=0
[ "${1:-}" = "--uninstall" ] && { remove=1; shift; }
prefix=${1:-${PREFIX:-$HOME/.local}}
files="bin/drummachine share/applications/drummachine.desktop share/mime/packages/drummachine.xml share/icons/hicolor/scalable/apps/drummachine.svg"
for size in 48x48 128x128 256x256; do files="$files share/icons/hicolor/$size/apps/drummachine.png"; done
for f in $files; do
  if [ "$remove" = 1 ]; then rm -f "$prefix/$f"; continue; fi
  [ -f "$here/$f" ] || continue
  mkdir -p "$prefix/$(dirname "$f")"
  cp "$here/$f" "$prefix/$f"
done
if [ "$remove" = 1 ]; then echo "removed from $prefix"; else
  chmod 755 "$prefix/bin/drummachine"
  # .songnotes files open in the app (when the freedesktop tools are installed)
  command -v update-mime-database >/dev/null && update-mime-database "$prefix/share/mime" >/dev/null 2>&1 || true
  command -v update-desktop-database >/dev/null && update-desktop-database "$prefix/share/applications" >/dev/null 2>&1 || true
  echo "installed to $prefix (run $prefix/bin/drummachine; put $prefix/bin on PATH if it is not)"
fi
