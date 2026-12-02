# incubator

Crates the plan puts in their own `weirdnet-*` repositories (`weirdnet-dsp`, `weirdnet-audio-plugin`, `weirdnet-audio-engine`, and the f32 `Waveform`
that belongs in `weirdnet-media`). They are written here, in the drum machine's workspace, because this repo may not modify a published
`weirdnet-*` crate or push to a WeirdBrains repo (see `AGENTS.md`). Each one keeps to the rules it will have upstream: no drum machine types,
no UI, pure Rust, edition 2024, BSD-3-Clause, tests with the code.

Extraction (a new repository per crate, publishing, `weirdnet-media` taking the waveform) needs Michael's go-ahead. Until then the app depends
on them by path. Proposals for the upstream change live in `docs/proposals/`.

| Crate | Becomes | Contents |
| --- | --- | --- |
| `weirdnet-dsp` | new repo `weirdnet-dsp` | biquad filters, dB and level helpers, fades. Pure functions over slices. |
| `weirdnet-waveform` | an addition to `weirdnet-media` | f32 `Waveform`, conversion to and from `weirdnet_media::Pcm`, gain, fade, normalise, pan, mix, WAV read and write (16, 24 and 32-bit float). |
| `weirdnet-audio-plugin` | new repo `weirdnet-audio-plugin` | `Plugin` trait, parameter schema, registry, chain with a content-hash cache key, built-ins gain, levels, frequencies. |
| `weirdnet-audio-engine` | new repo `weirdnet-audio-engine` | the `AudioSink` trait, a manual sink for tests, a cpal sink (feature `cpal`), a waveform player. The engine proper arrives in P3. |
