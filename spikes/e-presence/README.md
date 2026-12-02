# Spike E: presence directory and DM sync

Throwaway prototype. Its own workspace, never shipped. Result: [docs/spikes/e-presence.md](../../docs/spikes/e-presence.md).

```sh
CARGO_TARGET_DIR=/path/to/scratch cargo run --release            # every experiment, about 70 s (the expiry test waits 61 s)
CARGO_TARGET_DIR=/path/to/scratch cargo run --release -- e5      # one experiment: e1 to e5
```

Everything runs over real TCP on 127.0.0.1 with real `weirdnet-net` nodes and `weirdnet-service` sessions and feeds.
