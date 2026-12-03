#!/bin/sh
# P6e two-process run: two headless instances (the follower example) and the headless master
# and recorder (the master example), each its own process, in a private runtime folder (so a
# private registry) with a clean environment and no audio device. The instances print their
# transport position against the wall clock every 100 ms; this compares them.
#
#   CARGO_TARGET_DIR=... scripts/virtual/run-follow.sh
#   (build first: cargo build --release -p drummachine-live --examples)
#
# Optional: SECONDS_REC (default 10), DRIFT (ppm, default 200: left +DRIFT, right -DRIFT),
# LATENCY (right's output latency, frames, default 1024), OUT (default ~/.cache/dm-shots/p6e).
set -eu
T="${CARGO_TARGET_DIR:-target}/release/examples"
OUT="${OUT:-$HOME/.cache/dm-shots/p6e}"
SECONDS_REC="${SECONDS_REC:-10}"
DRIFT="${DRIFT:-200}"
LATENCY="${LATENCY:-1024}"
rm -rf "$OUT"
mkdir -p "$OUT"
R=$(mktemp -d)
chmod 700 "$R"
run() { env -i HOME="$HOME" PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$R" "$@"; }
run "$T/follower" left --block 256 --drift "$DRIFT" --seconds 60 > "$OUT/left.log" 2>&1 &
L=$!
run "$T/follower" right --block 480 --drift "-$DRIFT" --latency "$LATENCY" --seconds 60 > "$OUT/right.log" 2>&1 &
G=$!
sleep 1
run "$T/master" --seconds "$SECONDS_REC" --out "$OUT/take" > "$OUT/master.log" 2>&1 || echo "master failed"
wait $L $G || true
rm -rf "$R"
cat "$OUT/master.log"
grep -h "^done:\|follow " "$OUT/left.log" | sed 's/^/left: /'
grep -h "^done:\|follow " "$OUT/right.log" | sed 's/^/right: /'
# For each right position, the left position at the same wall time (from the nearest left
# line, moved on at 48 kHz), and the difference in frames.
awk '
  FNR == NR && $1 == "pos" { lt[++n] = $2; lp[n] = $3; next }
  $1 == "pos" {
    best = 0; bd = 1e18
    for (i = 1; i <= n; i++) { d = lt[i] - $2; if (d < 0) d = -d; if (d < bd) { bd = d; best = i } }
    if (best == 0 || bd > 60000) next
    diff = $3 - (lp[best] + ($2 - lt[best]) * 48000 / 1e6)
    k++; if (k == 1) first = diff
    a = diff < 0 ? -diff : diff; sum += a; if (a > max) max = a
  }
  END {
    if (k == 0) { print "no overlapping positions"; exit 1 }
    printf "compared %d positions: first difference %.1f frames, mean |difference| %.1f, max %.1f (%.2f ms)\n", k, first, sum / k, max, max / 48
  }
' "$OUT/left.log" "$OUT/right.log" | tee "$OUT/compare.txt"
