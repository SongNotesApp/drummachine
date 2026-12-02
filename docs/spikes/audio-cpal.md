# Spike 1: the thin engine on cpal (desktop)

Date: 2 Dec 2026. Code: [spikes/audio-cpal](../../spikes/audio-cpal). Raw output: [data/audio-cpal-run.txt](data/audio-cpal-run.txt).
Plan: P0 spike 1 (cpal plays a generated signal from a callback; measure round-trip latency with a loopback).

## Verdict

- **PASS for the engine path: cpal 0.18.2 works on Linux through its PipeWire host.** A generated impulse train written in an output
  callback came back through an input stream on every cycle, with steady callbacks, no xruns and no missed impulses.
- **The round-trip number is the software loop only. Needs a decision before it is quoted as a latency target.** There was no sound
  card in the loop (a private PipeWire with a null sink, nothing audible), so a DAC, an ADC and the card's own buffers are not in it.
- Choice of the audio library: the thin engine on cpal stands (as answered, question 2). Nothing in this spike argued against it.

## What was measured

Setup: cpal 0.18.2 with the `pipewire` feature; a private PipeWire 1.6.9 and WirePlumber 0.5.18 started with `env -i` in a throwaway
runtime directory, no D-Bus, hardware disabled, one `dm-null-sink` at 48 kHz stereo. The output stream played to the sink; the input
stream captured the sink's monitor. An impulse (0.9) was written every 250 ms; the input callback detected it. 20 s per size.
cpal's `BufferSize::Fixed(n)` was accepted for all sizes, and the device reports a range of 32 to 2048 frames.

| Buffer (frames) | Nominal | Callback interval mean, sd, p99, max (ms) | Write-to-read round trip, mean (sd) (ms) | Impulses out and back | Xruns |
| --- | --- | --- | --- | --- | --- |
| 64 | 1.33 ms | 1.33, 0.01, 1.34, 1.58 | 2.67 (0.00) | 79 and 79 | 0 |
| 128 | 2.67 ms | 2.67, 0.00, 2.68, 2.75 | 5.34 (0.00) | 79 and 79 | 0 |
| 256 | 5.33 ms | 5.33, 0.02, 5.35, 5.69 | 10.67 (0.01) | 79 and 79 | 0 |
| 512 | 10.67 ms | 10.67, 0.03, 10.70, 11.08 | 21.33 (0.01) | 79 and 79 | 0 |
| 1024 | 21.33 ms | 21.33, 0.04, 21.48, 21.74 | 42.67 (0.03) | 79 and 79 | 0 |

With 16 busy threads on all 16 logical cores (the audio threads compete with them): the callback interval stayed at its nominal mean
with sd 0.03 to 0.04 ms, the worst interval was 3.52 ms at 64 frames (nominal 1.33), 4.04 ms at 128 (2.67) and 6.37 ms at 256 (5.33),
still no xruns and no missed impulses.

How to read it:

- "Write-to-read round trip" is the time from my output callback writing the impulse to my input callback seeing it, measured with the
  monotonic clock plus the frame offset inside each buffer. It is exactly two buffers (one out, one in) with very little jitter. A real
  device adds its own latency on top, which this spike cannot see.
- cpal's own timestamps (`playback` and `capture`) gave a round trip of 0.00 ms for every size, because on this null-sink loop both
  come from the same graph cycle. They are not usable as a loopback measure here; the clock-based figure is.
- Sample format f32, 2 channels, 48 kHz only was offered by the device in this setup (the config list includes integer formats too).
- Two "Device disconnected" messages came at the end of each run when the streams were dropped. They did not occur during the run.

## Findings

1. Fixed buffers down to 64 frames (1.33 ms) ran cleanly on the PipeWire host, with no real-time scheduling. The kernel limit on
   real-time priority for this user is 0 and RTKit was not reachable in the private session, so every figure is without the `realtime`
   feature. Enabling it is a later, cheap experiment.
2. Which cpal host the app uses is a real choice on Linux. `cpal::available_hosts()` listed only ALSA here even with the `pipewire`
   feature compiled in; the PipeWire host was reachable by id (`HostId::PipeWire`). The ALSA host (the default) goes through the
   PipeWire ALSA plugin on Omarchy. Decision for later: default host or PipeWire host.
3. Without a session manager PipeWire never links a stream, so no callback runs. The harness needs WirePlumber in the private instance.

## Not tested

- Real hardware latency, the ALSA host and the PulseAudio host (they would play into the live session), and Bluetooth.
- Real-time scheduling, the engine's own mixer and scheduler, sample-accurate looping (P3), and glitch behaviour under heavy graph load.
- Android (see the Android and bridge spike), and the optional kira comparison (spike 4), which was not run.
