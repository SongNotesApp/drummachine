# Spike 3: signalsmith-stretch against timestretch and wsola on drums

Date: 2 Dec 2026. Code: [spikes/stretch](../../spikes/stretch). Raw tables: [data/stretch-run.md](data/stretch-run.md).
Listening files: [data/stretch-audio](data/stretch-audio). Plan: P0 spike 3 and main plan question 3 (start with
signalsmith-stretch, confirm it).

## Verdict

- **Objective checks: PASS for signalsmith-stretch as the starting choice, with caveats. Listening: not done, needs m3talsmith.** The plan
  says to confirm by ear. I cannot listen, so everything below is measured on synthetic drums (generated in code: a kick, a snare,
  a hat, a 440 Hz tone, and a 2 s loop at 120 BPM). The 17 WAV files are there for a listen.
- **`timestretch` 0.17.0 is a credible alternative and in places better** (bass pitch, steady transients, pure Rust, no C++ build). It is
  3 times slower than signalsmith (still about 1.7% of real time) and its output length is quantised by 0 to 3 ms.
- **`wsola` 0.3.0 (plus a resample for pitch) is not good enough for a grid: drop it.** Onsets drift 8 to 12 ms on average (up to 25 ms)
  and the output length is off by up to 20 ms.
- All three are MIT licensed (no GPL, as the plan requires). signalsmith-stretch builds C++ in its build script and compiled here
  with clang; whether it builds for Android is checked in the Android spike.

## Results (synthetic material, 48 kHz mono)

Drum loop, time stretch (pitch unchanged). Tempo above 1 is faster. Onset timing is the mean error of 12 hits against the
expected position, measured with a spectral-flux detector. Attack width is the width of the flux peak at half height, output over input
(1.0 is as crisp as the input). Pre-echo is the biggest flux before an onset relative to the onset, so more negative is cleaner.

| Backend | Tempo | Length error | Onset timing (ms) | Attack width | Pre-echo (dB) |
| --- | --- | --- | --- | --- | --- |
| signalsmith, default preset | 0.8 / 1.25 / 1.5 | 0 / 0 / 0 ms | 1.9 / 0.6 / 0.8 | 1.14 / 1.44 / 1.42 | -26 / -25 / -23 |
| signalsmith, 20 ms blocks | 0.8 / 1.25 / 1.5 | 0 / 0 / 0 ms | 1.4 / 0.6 / 0.5 | 1.33 / 1.00 / 1.06 | -28 / -27 / -25 |
| signalsmith, cheaper preset | 0.8 / 1.25 / 1.5 | 0 / 0 / 0 ms | 2.2 / 0.9 / 0.9 | 0.89 / 1.83 / 1.81 | -27 / -23 / -12 |
| timestretch | 0.8 / 1.25 / 1.5 | 0 / -2.9 / -1.6 ms | 1.5 / 1.7 / 1.9 | 1.22 / 1.22 / 1.25 | -29 / -27 / -26 |
| wsola | 0.8 / 1.25 / 1.5 | -5 / +10 / +13.3 ms | 8.6 / 11.0 / 11.5 | 1.03 / 1.36 / 1.33 | -2 / -26 / -8 |

At the extremes (tempo 0.5 and 2.0) signalsmith's default preset smears more at 0.5 (timing 6.7 ms, attack width 3.67), the 20 ms
blocks help (4.8 ms, 2.44) and timestretch holds best (5.2 ms, width 1.00 at 0.5; 2.0 ms at 2.0). wsola reaches 23 ms of timing error.

Pitch shift (length unchanged), pitch accuracy in cents. The kick figures carry about +5.9 cents of measurement bias (the unprocessed
kick reads 50.17 Hz), so read them against that.

| Backend | 440 Hz tone, -12 to +12 semitones | Kick (50 Hz tail) at -12 / -5 / +5 / +12 |
| --- | --- | --- |
| signalsmith, default preset | within 1.0 to 6.6 cents | +121 / +25 / -0.3 / +17 |
| signalsmith, 20 ms blocks | up to 39.5 cents (at -5) | +719 / +404 / +78 / -14 |
| signalsmith, cheaper preset | up to 9.6 cents | +364 / +136 / +55 / -20 |
| timestretch | within 1.5 cents | +77 / +5.6 / +6.0 / +6.2 |
| wsola (resample, then stretch) | within 0.1 cents | +199 / +9 / +4 / +2 |

Under time stretch the tone's pitch was unchanged (0.0 cents) for every backend. Its spectrum distance from the input differs a lot:
wsola 0.2 to 0.7 dB, timestretch 1.6 to 2.7, signalsmith default 7.7 to 20, 20 ms blocks 13.6 to 25, cheaper preset 23 to 43. So
signalsmith changes a steady tone's spectrum most; I cannot say how that sounds without listening. The drum loop's mean onset timing
under a +/-5 semitone shift stayed within 1.3 ms for signalsmith and timestretch and was 8.8 to 12.1 ms for wsola.

Speed (2 s loop, release build, mean of 20 runs):

| Backend | Stretch 1.25x | Pitch +5 | Real-time factor |
| --- | --- | --- | --- |
| signalsmith, default preset | 13.3 ms | 18.2 ms | 0.5% to 0.7% |
| signalsmith, cheaper preset | 9.6 ms | 13.0 ms | 0.4% to 0.5% |
| signalsmith, 20 ms blocks | 12.4 ms | 17.1 ms | 0.5% to 0.7% |
| timestretch | 42.7 ms | 39.9 ms | 1.6% to 1.7% |
| wsola | 71.1 ms | 88.9 ms | 2.9% to 3.6% |

signalsmith-stretch's default preset has a latency of 2,880 frames in and 2,880 out at 48 kHz (60 ms each). That is fine for offline
and for committed instruments, and matters if stretching is ever done live.

## Findings

1. **Short blocks trade bass for crispness.** signalsmith with 20 ms blocks keeps attacks sharpest and onsets tightest but cannot resolve a
   50 Hz kick when pitch-shifting (hundreds of cents of error). A per-sound choice (short blocks for hats and snares, the default for
   kicks and tonal samples) is an option, not tested for the in-between cases.
2. **Large downward shifts of a bass drum are poor in all the phase-vocoder style backends** (-12 semitones puts the kick at 25 Hz).
   A resample is exact in pitch (wsola's row) and only drifts in time. That is the plan's approach A and B tradeoff, now with numbers.
3. **timestretch's length is not exact.** It follows its hop size (up to 2.9 ms short in these runs). The engine must not assume the
   output length; align by the reported length, or take signalsmith's exact length.
4. The plan's soft limits: nothing here argues for a tighter limit than the plan's. Tempo 0.5 to 2.0 and +/-12 semitones all ran and
   were measurably worse at the extremes, as expected.

## Not tested

- Listening (the plan's test is by ear). Real drum recordings, stereo material, and a snare with a long ring.
- Stretching of long loops (more than a few seconds), live changes while playing, and gapless looping with the tail.
- signalsmith-stretch on Android (build and speed), formant control, and multichannel.
- Memory use.
