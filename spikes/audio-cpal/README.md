# Spike 1: the thin engine on cpal

Throwaway. Result: [docs/spikes/audio-cpal.md](../../docs/spikes/audio-cpal.md).

`scripts/run.sh` starts a private PipeWire and WirePlumber (own runtime dir, `env -i`, no D-Bus, no hardware, one null sink), runs the
harness against it and stops it. The harness refuses to run against anything else, so it can never play into the user's session.

```sh
CARGO_TARGET_DIR=/path/to/scratch cargo build --release
CARGO_TARGET_DIR=/path/to/scratch scripts/run.sh 20            # 20 s for each of 64, 128, 256, 512, 1024 frames
DM_LOAD=16 CARGO_TARGET_DIR=/path/to/scratch scripts/run.sh 15 64 128 256   # with busy threads
```
