#!/usr/bin/env bash
# Writes the SongNotes theme tokens out from their one source, crates/songnotes-theme:
#   - this repo's Flutter app: app/lib/theme/tokens.dart
#   - each repo given: a copy of the crate in <repo>/vendor/songnotes-theme, and if it has a Flutter app <repo>/app/lib/theme/tokens.dart
#     and a copy of this app's app/lib/theme/theme.dart (the Material theme built from the tokens)
# Usage: scripts/theme/sync.sh [REPO...]     e.g. scripts/theme/sync.sh ../controller ../monitor ../collab
# Then run each repo's checks; the crate's tests fail in any repo whose Dart tokens are stale.
set -euo pipefail
here="$(cd "$(dirname "$0")/../.." && pwd)"
crate="$here/crates/songnotes-theme"
dart="$(mktemp)"
trap 'rm -f "$dart"' EXIT
(cd "$here" && cargo run -q -p songnotes-theme --example dart) >"$dart"
write_dart() {
  mkdir -p "$1/app/lib/theme"
  cp "$dart" "$1/app/lib/theme/tokens.dart"
  echo "wrote $(basename "$1")/app/lib/theme/tokens.dart"
  if [ "$1" != "$here" ]; then
    cp "$here/app/lib/theme/theme.dart" "$1/app/lib/theme/theme.dart"
    echo "copied app/lib/theme/theme.dart to $(basename "$1")"
  fi
}
write_dart "$here"
for repo in "$@"; do
  repo="$(cd "$repo" && pwd)"
  rm -rf "$repo/vendor/songnotes-theme"
  mkdir -p "$repo/vendor/songnotes-theme"
  cp -r "$crate/Cargo.toml" "$crate/src" "$crate/examples" "$repo/vendor/songnotes-theme/"
  printf '%s\n' "A copy of crates/songnotes-theme from the drum machine repo, written by its scripts/theme/sync.sh. Do not edit here." \
    >"$repo/vendor/songnotes-theme/README.md"
  echo "copied the crate to $(basename "$repo")/vendor/songnotes-theme"
  if [ -d "$repo/app/lib" ]; then write_dart "$repo"; fi
done
