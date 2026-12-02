# Spike 3: stretch and pitch backends on drum material

Throwaway. Result: [docs/spikes/stretch.md](../../docs/spikes/stretch.md).

```sh
CARGO_TARGET_DIR=/path/to/scratch cargo build --release
CARGO_TARGET_DIR=/path/to/scratch ./release/spike-stretch OUT_DIR > results.md   # also writes loop WAVs to OUT_DIR
```

Needs a C++ compiler (the signalsmith-stretch build script). The material is synthetic and generated in code, so nothing is licensed or recorded.
