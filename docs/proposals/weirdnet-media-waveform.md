# Proposal: an `f32` `Waveform` in `weirdnet-media`

Status: **done, released.** m3talsmith gave the go-ahead on 2 Dec 2026. The `waveform` module is in [weirdnet-media 0.2.0](https://crates.io/crates/weirdnet-media/0.2.0)
(tag [v0.2.0](https://github.com/WeirdBrains/weirdnet-media/releases/tag/v0.2.0)) and it depends on [weirdnet-dsp](https://crates.io/crates/weirdnet-dsp) (0.1.1).
The sections below are the original proposal, kept for the reasoning; "What was done" at the end records how it landed.

## Why

The drum machine plan (P1) calls for an immutable `f32` waveform that cloning shares, with gain, fades, normalise, pan, mix and WAV I/O at 16, 24 and
32-bit float. `weirdnet-media` 0.1.0 has `pcm::Pcm`: interleaved `i16` with `sample_rate` and `channels`, plus `encode_wav` and `decode_wav` for 16-bit.
That is right for what it does today (speech, VAD, transcription) and wrong for editing and mixing: every operation would round to 16 bits, a sum
cannot exceed full scale and come back, and the audio thread cannot share an `i16` buffer without copying it.

## What is proposed

A new module `weirdnet_media::waveform` (or a separate crate if the owner prefers; the code does not care) with:

| Item | Behaviour |
| --- | --- |
| `Waveform { sample_rate, channels, samples: Arc<[f32]> }` | Immutable, cloning shares the samples. Constructor checks rate and channels above zero and whole frames. Samples are not clamped. |
| `Waveform::from_pcm(&Pcm)` and `to_pcm()` | `i16 / 32768` on the way in, scaled, rounded and clamped on the way out. **Every `i16` value round-trips exactly** (tested over the full range). NaN becomes 0. |
| Gain, fades, normalise (peak, RMS), ceiling, pan, mono and stereo, slice | Each returns a new waveform. A no-op (0 dB, centre pan, ceiling not reached, silence) returns a clone that shares the samples. The ceiling is gain reduction, not clipping. |
| `mix(&[MixSource])` | Sums sources with a gain and a start offset. Length-capped (20 minutes at 48 kHz) so an offset typo cannot allocate gigabytes. |
| `from_wav` and `to_wav(WavFormat)` | Reads 8/16/24/32-bit integer and 32/64-bit float, plain and extensible headers, any chunk order, padding, streamed sizes; never allocates from a header's claim. Writes 16-bit, 24-bit and 32-bit float. |

`weirdnet-dsp` (biquads, fades, level maths) is a separate new crate that `Waveform` depends on. It has no audio types, so `weirdnet-media` could depend on
it without pulling anything else in.

## Compatibility

- Additive: `Pcm`, `encode_wav` and `decode_wav` are untouched. No existing signature changes.
- Interoperates with them in both directions. The tests write with `weirdnet_media::pcm::encode_wav` and read with `Waveform::from_wav`, and write with
  `Waveform::to_wav(Pcm16)` and read with `decode_wav`; both are byte-for-byte consistent on the samples.
- One small difference to know about: `to_wav` writes a plain 16-byte `fmt` chunk for PCM and an 18-byte one with a `fact` chunk for float. `decode_wav` was only tested here on the PCM output.

## Tests that move with it

`weirdnet-waveform`: 42 unit tests (incl. all-`i16` round trip, header bytes, extensible and streamed WAVs, truncation and bit-flip fuzz that must never panic,
and a mix and ops suite). `weirdnet-dsp`: 22 (filter responses against the designed curve, stability across Q, fades, level helpers).

## Open points, as decided

1. Module or own crate: a module, `weirdnet_media::waveform`. A separate `weirdnet-waveform` crate was not created.
2. 24-bit and float WAV writing: kept in `Waveform` (no ffmpeg needed on Android).
3. MSRV: the new repos use edition 2024 and `rust-version` 1.99, like the other Weirdnet crates.

## What was done

- [weirdnet-dsp](https://github.com/WeirdBrains/weirdnet-dsp) 0.1.0 (a new repository), then 0.1.1 (README fixes).
- [weirdnet-media](https://github.com/WeirdBrains/weirdnet-media) 0.2.0 adds the `waveform` module (additive: `Pcm`, `encode_wav` and `decode_wav` are untouched) and moves its releases to the vendored Rust `weirdnet-release`.
- [weirdnet-audio-plugin](https://github.com/WeirdBrains/weirdnet-audio-plugin) 0.1.0 and [weirdnet-audio-engine](https://github.com/WeirdBrains/weirdnet-audio-engine) 0.1.0 (new repositories), both on `weirdnet_media::waveform::Waveform`.
- This repo depends on the published versions from crates.io and the former incubator directory is gone. The tests moved with the code: 22 in dsp, 42 in the waveform module, 36 and 2 in the plugin crate, 16 and 1 in the engine (plus doc examples), and `crates/drummachine-core/tests/weirdnet_audio.rs` checks that the released crates work together from here.
