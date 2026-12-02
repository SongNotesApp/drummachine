# Proposal: an `f32` `Waveform` in `weirdnet-media`

Status: local proposal. Nothing was pushed to a WeirdBrains repository. The code exists and is tested in this repo as the incubating crate
[`incubator/weirdnet-waveform`](../../incubator/weirdnet-waveform). This repo may not modify a published `weirdnet-*` crate (AGENTS.md), so the change
is described here for whoever owns `weirdnet-media`, and moves only on Michael's go-ahead.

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

## Open points for the owner

1. Module in `weirdnet-media` or its own crate (`weirdnet-waveform`)? The code is written to work as either.
2. 24-bit and float WAV writing: keep it here, or leave file formats to `weirdnet-media`'s ffmpeg path and keep `Waveform` to PCM bytes? WAV is small enough to be worth owning (no ffmpeg needed on Android).
3. MSRV: the incubating crates use edition 2024 and `slice::as_chunks` (Rust 1.88 or newer).

## What happens on a go-ahead

Copy the two crates into `weirdnet-media` (or new repos), publish `weirdnet-dsp` first, then switch this repo's path dependencies to the published versions.
Until then the drum machine depends on them by path and nothing outside this repo changes.
