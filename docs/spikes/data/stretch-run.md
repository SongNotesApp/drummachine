Measurement baseline on the unprocessed input: kick tail peak 50.17 Hz (designed 50 Hz, so about +5.9 cents of bias in every kick pitch figure), tone peak 440.00 Hz (440 Hz).

Synthetic material at 48 kHz mono: kick (sweep 170 to 50 Hz), snare, hat, 440 Hz tone, 2 s drum loop at 120 BPM. Onsets start 50 ms in.

## Time stretch (pitch unchanged); tempo > 1 is faster and shorter

| backend | sound | tempo | length error (ms) | onset timing error mean / max (ms) | attack width (flux peak FWHM), output / input | worst pre-echo (dB re onset peak) | pitch error (cents) | spectrum distance (dB) |
|---|---|---|---|---|---|---|---|---|
| signalsmith default preset | kick | 0.5 | +0.0 | 29.0 / 29.0 | 0.50 | -5 | +7.3 | 0.8 |
| signalsmith default preset | kick | 0.8 | +0.0 | 17.0 / 17.0 | 0.50 | -0 | +7.4 | 1.3 |
| signalsmith default preset | kick | 1.25 | +0.0 | 0.4 / 0.4 | 1.00 | -29 | +3.0 | 1.5 |
| signalsmith default preset | kick | 1.5 | +0.0 | 8.0 / 8.0 | 0.50 | -1 | -0.3 | 1.1 |
| signalsmith default preset | kick | 2 | +0.0 | 6.0 / 6.0 | 0.50 | -10 | -4.8 | 1.1 |
| signalsmith default preset | snare | 0.5 | +0.0 | 17.0 / 17.0 | 12.00 | -1 | - | 1.2 |
| signalsmith default preset | snare | 0.8 | +0.0 | 2.2 / 2.2 | 1.50 | -26 | - | 1.0 |
| signalsmith default preset | snare | 1.25 | +0.0 | 0.4 / 0.4 | 5.00 | -27 | - | 1.1 |
| signalsmith default preset | snare | 1.5 | +0.0 | 2.3 / 2.3 | 4.00 | -22 | - | 1.0 |
| signalsmith default preset | snare | 2 | +0.0 | 0.5 / 0.5 | 2.50 | -12 | - | 1.1 |
| signalsmith default preset | hat | 0.5 | +0.0 | 6.0 / 6.0 | 2.33 | -19 | - | 0.9 |
| signalsmith default preset | hat | 0.8 | +0.0 | 1.2 / 1.2 | 0.67 | -34 | - | 1.4 |
| signalsmith default preset | hat | 1.25 | +0.0 | 0.6 / 0.6 | 2.00 | -34 | - | 1.4 |
| signalsmith default preset | hat | 1.5 | +0.0 | 1.3 / 1.3 | 1.67 | -30 | - | 0.9 |
| signalsmith default preset | hat | 2 | +0.0 | 0.5 / 0.5 | 1.67 | -20 | - | 1.1 |
| signalsmith default preset | tone 440 Hz | 0.5 | +0.0 | - | - | - | -0.0 | 20.3 |
| signalsmith default preset | tone 440 Hz | 0.8 | +0.0 | - | - | - | -0.0 | 9.7 |
| signalsmith default preset | tone 440 Hz | 1.25 | +0.0 | - | - | - | -0.0 | 7.7 |
| signalsmith default preset | tone 440 Hz | 1.5 | +0.0 | - | - | - | +0.0 | 8.3 |
| signalsmith default preset | tone 440 Hz | 2 | +0.0 | - | - | - | -0.0 | 16.6 |
| signalsmith default preset | drum loop | 0.5 | +0.0 | 6.7 / 9.0 | 3.67 | -13 | - | 1.5 |
| signalsmith default preset | drum loop | 0.8 | +0.0 | 1.9 / 2.2 | 1.14 | -26 | - | 0.3 |
| signalsmith default preset | drum loop | 1.25 | +0.0 | 0.6 / 0.6 | 1.44 | -25 | - | 0.3 |
| signalsmith default preset | drum loop | 1.5 | +0.0 | 0.8 / 1.3 | 1.42 | -23 | - | 0.8 |
| signalsmith default preset | drum loop | 2 | +0.0 | 0.9 / 1.5 | 1.83 | -16 | - | 1.3 |
| signalsmith cheaper preset | kick | 0.5 | +0.0 | 32.0 / 32.0 | 0.50 | -2 | +14.4 | 7.3 |
| signalsmith cheaper preset | kick | 0.8 | +0.0 | 19.0 / 19.0 | 0.50 | -0 | +8.1 | 2.9 |
| signalsmith cheaper preset | kick | 1.25 | +0.0 | 3.6 / 3.6 | 0.50 | -19 | +2.2 | 1.7 |
| signalsmith cheaper preset | kick | 1.5 | +0.0 | 0.0 / 0.0 | 0.50 | -20 | -1.5 | 4.8 |
| signalsmith cheaper preset | kick | 2 | +0.0 | 10.0 / 10.0 | 1.00 | -2 | -13.3 | 3.9 |
| signalsmith cheaper preset | snare | 0.5 | +0.0 | 15.0 / 15.0 | 9.50 | -5 | - | 1.3 |
| signalsmith cheaper preset | snare | 0.8 | +0.0 | 2.2 / 2.2 | 1.50 | -28 | - | 1.0 |
| signalsmith cheaper preset | snare | 1.25 | +0.0 | 1.6 / 1.6 | 4.50 | -26 | - | 0.9 |
| signalsmith cheaper preset | snare | 1.5 | +0.0 | 2.7 / 2.7 | 1.00 | -9 | - | 1.1 |
| signalsmith cheaper preset | snare | 2 | +0.0 | 7.5 / 7.5 | 5.50 | -4 | - | 1.7 |
| signalsmith cheaper preset | hat | 0.5 | +0.0 | 9.0 / 9.0 | 3.00 | -17 | - | 1.1 |
| signalsmith cheaper preset | hat | 0.8 | +0.0 | 2.2 / 2.2 | 1.00 | -34 | - | 1.4 |
| signalsmith cheaper preset | hat | 1.25 | +0.0 | 0.6 / 0.6 | 2.00 | -33 | - | 1.5 |
| signalsmith cheaper preset | hat | 1.5 | +0.0 | 1.3 / 1.3 | 2.67 | -26 | - | 0.5 |
| signalsmith cheaper preset | hat | 2 | +0.0 | 0.5 / 0.5 | 3.33 | -15 | - | 1.3 |
| signalsmith cheaper preset | tone 440 Hz | 0.5 | +0.0 | - | - | - | +0.0 | 37.5 |
| signalsmith cheaper preset | tone 440 Hz | 0.8 | +0.0 | - | - | - | +0.0 | 38.8 |
| signalsmith cheaper preset | tone 440 Hz | 1.25 | +0.0 | - | - | - | +0.0 | 23.5 |
| signalsmith cheaper preset | tone 440 Hz | 1.5 | +0.0 | - | - | - | +0.0 | 35.1 |
| signalsmith cheaper preset | tone 440 Hz | 2 | +0.0 | - | - | - | +0.0 | 43.4 |
| signalsmith cheaper preset | drum loop | 0.5 | +0.0 | 12.0 / 18.0 | 4.44 | -1 | - | 1.3 |
| signalsmith cheaper preset | drum loop | 0.8 | +0.0 | 2.2 / 3.2 | 0.89 | -27 | - | 0.3 |
| signalsmith cheaper preset | drum loop | 1.25 | +0.0 | 0.9 / 1.6 | 1.83 | -23 | - | 0.3 |
| signalsmith cheaper preset | drum loop | 1.5 | +0.0 | 0.9 / 2.7 | 1.81 | -12 | - | 1.0 |
| signalsmith cheaper preset | drum loop | 2 | +0.0 | 1.0 / 1.5 | 2.03 | -13 | - | 1.1 |
| signalsmith 20 ms blocks | kick | 0.5 | +0.0 | 4.0 / 4.0 | 0.50 | -21 | +6.2 | 2.5 |
| signalsmith 20 ms blocks | kick | 0.8 | +0.0 | 10.0 / 10.0 | 0.50 | -1 | +6.4 | 1.2 |
| signalsmith 20 ms blocks | kick | 1.25 | +0.0 | 0.4 / 0.4 | 1.00 | -51 | +5.9 | 1.5 |
| signalsmith 20 ms blocks | kick | 1.5 | +0.0 | 1.0 / 1.0 | 1.00 | -57 | +5.8 | 1.1 |
| signalsmith 20 ms blocks | kick | 2 | +0.0 | 2.0 / 2.0 | 0.50 | -62 | -9.2 | 1.8 |
| signalsmith 20 ms blocks | snare | 0.5 | +0.0 | 5.0 / 5.0 | 1.50 | -28 | - | 1.6 |
| signalsmith 20 ms blocks | snare | 0.8 | +0.0 | 1.2 / 1.2 | 1.50 | -55 | - | 1.0 |
| signalsmith 20 ms blocks | snare | 1.25 | +0.0 | 0.6 / 0.6 | 1.50 | -60 | - | 1.4 |
| signalsmith 20 ms blocks | snare | 1.5 | +0.0 | 0.3 / 0.3 | 1.00 | -53 | - | 1.1 |
| signalsmith 20 ms blocks | snare | 2 | +0.0 | 1.5 / 1.5 | 1.50 | -53 | - | 1.8 |
| signalsmith 20 ms blocks | hat | 0.5 | +0.0 | 4.0 / 4.0 | 2.67 | -27 | - | 2.1 |
| signalsmith 20 ms blocks | hat | 0.8 | +0.0 | 1.2 / 1.2 | 1.33 | -57 | - | 1.5 |
| signalsmith 20 ms blocks | hat | 1.25 | +0.0 | 0.6 / 0.6 | 1.00 | -59 | - | 1.3 |
| signalsmith 20 ms blocks | hat | 1.5 | +0.0 | 0.3 / 0.3 | 1.00 | -54 | - | 1.3 |
| signalsmith 20 ms blocks | hat | 2 | +0.0 | 1.5 / 1.5 | 1.00 | -55 | - | 1.1 |
| signalsmith 20 ms blocks | tone 440 Hz | 0.5 | +0.0 | - | - | - | -0.0 | 25.4 |
| signalsmith 20 ms blocks | tone 440 Hz | 0.8 | +0.0 | - | - | - | +0.0 | 15.0 |
| signalsmith 20 ms blocks | tone 440 Hz | 1.25 | +0.0 | - | - | - | -0.0 | 13.8 |
| signalsmith 20 ms blocks | tone 440 Hz | 1.5 | +0.0 | - | - | - | +0.0 | 13.6 |
| signalsmith 20 ms blocks | tone 440 Hz | 2 | +0.0 | - | - | - | -0.0 | 21.9 |
| signalsmith 20 ms blocks | drum loop | 0.5 | +0.0 | 4.8 / 6.0 | 2.44 | -22 | - | 2.2 |
| signalsmith 20 ms blocks | drum loop | 0.8 | +0.0 | 1.4 / 1.8 | 1.33 | -28 | - | 0.6 |
| signalsmith 20 ms blocks | drum loop | 1.25 | +0.0 | 0.6 / 0.6 | 1.00 | -27 | - | 0.6 |
| signalsmith 20 ms blocks | drum loop | 1.5 | +0.0 | 0.5 / 1.0 | 1.06 | -25 | - | 1.1 |
| signalsmith 20 ms blocks | drum loop | 2 | +0.0 | 1.5 / 1.5 | 1.00 | -24 | - | 1.2 |
| timestretch 0.17.0 | kick | 0.5 | +0.0 | 3.0 / 3.0 | 1.50 | -55 | +6.2 | 1.5 |
| timestretch 0.17.0 | kick | 0.8 | +0.0 | 1.0 / 1.0 | 1.00 | -60 | +6.0 | 0.5 |
| timestretch 0.17.0 | kick | 1.25 | -0.8 | 2.6 / 2.6 | 0.50 | -51 | +5.7 | 1.7 |
| timestretch 0.17.0 | kick | 1.5 | -0.4 | 9.0 / 9.0 | 0.50 | -1 | +5.5 | 1.9 |
| timestretch 0.17.0 | kick | 2 | +0.0 | 5.0 / 5.0 | 0.50 | -17 | +5.1 | 3.5 |
| timestretch 0.17.0 | snare | 0.5 | +0.0 | 4.0 / 4.0 | 1.00 | -69 | - | 1.1 |
| timestretch 0.17.0 | snare | 0.8 | +0.0 | 1.2 / 1.2 | 1.50 | -63 | - | 0.8 |
| timestretch 0.17.0 | snare | 1.25 | -0.6 | 0.6 / 0.6 | 1.50 | -54 | - | 1.5 |
| timestretch 0.17.0 | snare | 1.5 | -0.4 | 1.3 / 1.3 | 1.00 | -70 | - | 1.3 |
| timestretch 0.17.0 | snare | 2 | +0.0 | 1.5 / 1.5 | 1.50 | -59 | - | 3.0 |
| timestretch 0.17.0 | hat | 0.5 | +0.0 | 4.0 / 4.0 | 1.33 | -91 | - | 1.3 |
| timestretch 0.17.0 | hat | 0.8 | +0.0 | 1.2 / 1.2 | 1.33 | -70 | - | 1.2 |
| timestretch 0.17.0 | hat | 1.25 | -0.4 | 0.6 / 0.6 | 1.33 | -60 | - | 2.2 |
| timestretch 0.17.0 | hat | 1.5 | -0.2 | 1.3 / 1.3 | 1.33 | -74 | - | 2.6 |
| timestretch 0.17.0 | hat | 2 | +0.0 | 1.5 / 1.5 | 1.33 | -64 | - | 3.4 |
| timestretch 0.17.0 | tone 440 Hz | 0.5 | +0.0 | - | - | - | -0.0 | 2.7 |
| timestretch 0.17.0 | tone 440 Hz | 0.8 | +0.0 | - | - | - | +0.0 | 2.0 |
| timestretch 0.17.0 | tone 440 Hz | 1.25 | -1.2 | - | - | - | -0.0 | 1.8 |
| timestretch 0.17.0 | tone 440 Hz | 1.5 | -0.6 | - | - | - | -0.0 | 1.8 |
| timestretch 0.17.0 | tone 440 Hz | 2 | +0.0 | - | - | - | -0.0 | 1.6 |
| timestretch 0.17.0 | drum loop | 0.5 | +0.0 | 5.2 / 8.0 | 1.00 | -30 | - | 0.8 |
| timestretch 0.17.0 | drum loop | 0.8 | +0.0 | 1.5 / 2.2 | 1.22 | -29 | - | 0.5 |
| timestretch 0.17.0 | drum loop | 1.25 | -2.9 | 1.7 / 2.6 | 1.22 | -27 | - | 1.2 |
| timestretch 0.17.0 | drum loop | 1.5 | -1.6 | 1.9 / 2.7 | 1.25 | -26 | - | 1.6 |
| timestretch 0.17.0 | drum loop | 2 | +0.0 | 2.0 / 2.5 | 1.17 | -24 | - | 2.3 |
| wsola 0.3.0 | kick | 0.5 | -10.0 | 1.0 / 1.0 | 1.50 | -217 | +4.3 | 2.3 |
| wsola 0.3.0 | kick | 0.8 | -2.5 | 9.0 / 9.0 | 1.00 | -216 | +4.7 | 0.7 |
| wsola 0.3.0 | kick | 1.25 | +5.0 | 17.6 / 17.6 | 0.50 | -13 | +7.2 | 6.1 |
| wsola 0.3.0 | kick | 1.5 | +16.7 | 13.0 / 13.0 | 1.00 | -216 | +9.1 | 2.1 |
| wsola 0.3.0 | kick | 2 | +20.0 | 20.0 / 20.0 | 0.50 | -7 | +9.6 | 10.6 |
| wsola 0.3.0 | snare | 0.5 | -20.0 | 3.0 / 3.0 | 1.50 | -225 | - | 2.0 |
| wsola 0.3.0 | snare | 0.8 | +2.5 | 9.2 / 9.2 | 1.00 | -225 | - | 1.0 |
| wsola 0.3.0 | snare | 1.25 | +10.0 | 15.4 / 15.4 | 4.50 | -219 | - | 3.9 |
| wsola 0.3.0 | snare | 1.5 | +8.3 | 12.7 / 12.7 | 1.00 | -224 | - | 2.2 |
| wsola 0.3.0 | snare | 2 | +10.0 | 14.5 / 14.5 | 6.50 | -15 | - | 7.3 |
| wsola 0.3.0 | hat | 0.5 | -20.0 | 3.0 / 3.0 | 1.33 | -225 | - | 2.3 |
| wsola 0.3.0 | hat | 0.8 | +2.5 | 9.2 / 9.2 | 1.00 | -225 | - | 1.0 |
| wsola 0.3.0 | hat | 1.25 | +4.0 | 14.4 / 14.4 | 3.00 | -29 | - | 4.3 |
| wsola 0.3.0 | hat | 1.5 | +8.3 | 12.7 / 12.7 | 0.67 | -224 | - | 2.2 |
| wsola 0.3.0 | hat | 2 | +10.0 | 10.5 / 10.5 | 5.00 | -214 | - | 2.8 |
| wsola 0.3.0 | tone 440 Hz | 0.5 | -20.0 | - | - | - | +0.0 | 0.2 |
| wsola 0.3.0 | tone 440 Hz | 0.8 | -5.0 | - | - | - | -0.0 | 0.2 |
| wsola 0.3.0 | tone 440 Hz | 1.25 | +10.0 | - | - | - | +0.0 | 0.3 |
| wsola 0.3.0 | tone 440 Hz | 1.5 | +8.3 | - | - | - | +0.0 | 0.4 |
| wsola 0.3.0 | tone 440 Hz | 2 | +10.0 | - | - | - | +0.0 | 0.7 |
| wsola 0.3.0 | drum loop | 0.5 | -20.0 | 7.1 / 23.0 | 1.03 | -0 | - | 2.3 |
| wsola 0.3.0 | drum loop | 0.8 | -5.0 | 8.6 / 14.2 | 1.03 | -2 | - | 0.7 |
| wsola 0.3.0 | drum loop | 1.25 | +10.0 | 11.0 / 15.4 | 1.36 | -26 | - | 0.8 |
| wsola 0.3.0 | drum loop | 1.5 | +13.3 | 11.5 / 17.0 | 1.33 | -8 | - | 1.4 |
| wsola 0.3.0 | drum loop | 2 | +10.0 | 12.2 / 16.5 | 2.25 | -11 | - | 1.8 |

## Pitch shift (length unchanged)

| backend | sound | semitones | length error (ms) | onset timing error mean / max (ms) | attack width (flux peak FWHM), output / input | worst pre-echo (dB re onset peak) | pitch error (cents) |
|---|---|---|---|---|---|---|---|
| signalsmith default preset | kick | -12 | +0.0 | 0.0 / 0.0 | 1.00 | -28 | +121.3 |
| signalsmith default preset | kick | -5 | +0.0 | 0.0 / 0.0 | 1.00 | -33 | +24.6 |
| signalsmith default preset | kick | -2 | +0.0 | 0.0 / 0.0 | 1.50 | -35 | +7.5 |
| signalsmith default preset | kick | +2 | +0.0 | 0.0 / 0.0 | 1.00 | -28 | +41.4 |
| signalsmith default preset | kick | +5 | +0.0 | 1.0 / 1.0 | 1.00 | -25 | -0.3 |
| signalsmith default preset | kick | +12 | +0.0 | 0.0 / 0.0 | 2.00 | -20 | +16.6 |
| signalsmith default preset | snare | -12 | +0.0 | 3.0 / 3.0 | 2.50 | -13 | - |
| signalsmith default preset | snare | -5 | +0.0 | 0.0 / 0.0 | 5.50 | -25 | - |
| signalsmith default preset | snare | -2 | +0.0 | 0.0 / 0.0 | 2.00 | -33 | - |
| signalsmith default preset | snare | +2 | +0.0 | 1.0 / 1.0 | 1.50 | -38 | - |
| signalsmith default preset | snare | +5 | +0.0 | 2.0 / 2.0 | 1.50 | -25 | - |
| signalsmith default preset | snare | +12 | +0.0 | 1.0 / 1.0 | 2.50 | -21 | - |
| signalsmith default preset | hat | -12 | +0.0 | 2.0 / 2.0 | 2.33 | -18 | - |
| signalsmith default preset | hat | -5 | +0.0 | 1.0 / 1.0 | 2.33 | -30 | - |
| signalsmith default preset | hat | -2 | +0.0 | 0.0 / 0.0 | 1.33 | -39 | - |
| signalsmith default preset | hat | +2 | +0.0 | 1.0 / 1.0 | 0.67 | -37 | - |
| signalsmith default preset | hat | +5 | +0.0 | 1.0 / 1.0 | 1.00 | -33 | - |
| signalsmith default preset | hat | +12 | +0.0 | 1.0 / 1.0 | 1.00 | -24 | - |
| signalsmith default preset | tone 440 Hz | -12 | +0.0 | - | - | - | +6.6 |
| signalsmith default preset | tone 440 Hz | -5 | +0.0 | - | - | - | +3.7 |
| signalsmith default preset | tone 440 Hz | -2 | +0.0 | - | - | - | +3.5 |
| signalsmith default preset | tone 440 Hz | +2 | +0.0 | - | - | - | +2.1 |
| signalsmith default preset | tone 440 Hz | +5 | +0.0 | - | - | - | +2.3 |
| signalsmith default preset | tone 440 Hz | +12 | +0.0 | - | - | - | +1.0 |
| signalsmith default preset | drum loop | -12 | +0.0 | 2.6 / 4.0 | 2.19 | -12 | - |
| signalsmith default preset | drum loop | -5 | +0.0 | 0.7 / 1.0 | 1.86 | -23 | - |
| signalsmith default preset | drum loop | -2 | +0.0 | 0.2 / 1.0 | 1.50 | -27 | - |
| signalsmith default preset | drum loop | +2 | +0.0 | 0.8 / 1.0 | 0.78 | -27 | - |
| signalsmith default preset | drum loop | +5 | +0.0 | 1.2 / 2.0 | 1.06 | -24 | - |
| signalsmith default preset | drum loop | +12 | +0.0 | 1.0 / 1.0 | 1.36 | -15 | - |
| signalsmith cheaper preset | kick | -12 | +0.0 | 2.0 / 2.0 | 1.50 | -15 | +364.1 |
| signalsmith cheaper preset | kick | -5 | +0.0 | 3.0 / 3.0 | 0.50 | -27 | +135.6 |
| signalsmith cheaper preset | kick | -2 | +0.0 | 1.0 / 1.0 | 0.50 | -31 | +64.3 |
| signalsmith cheaper preset | kick | +2 | +0.0 | 2.0 / 2.0 | 0.50 | -31 | +91.6 |
| signalsmith cheaper preset | kick | +5 | +0.0 | 0.0 / 0.0 | 1.00 | -26 | +54.9 |
| signalsmith cheaper preset | kick | +12 | +0.0 | 0.0 / 0.0 | 1.00 | -27 | -19.6 |
| signalsmith cheaper preset | snare | -12 | +0.0 | 7.0 / 7.0 | 7.00 | -4 | - |
| signalsmith cheaper preset | snare | -5 | +0.0 | 0.0 / 0.0 | 6.00 | -23 | - |
| signalsmith cheaper preset | snare | -2 | +0.0 | 1.0 / 1.0 | 2.50 | -29 | - |
| signalsmith cheaper preset | snare | +2 | +0.0 | 1.0 / 1.0 | 1.50 | -37 | - |
| signalsmith cheaper preset | snare | +5 | +0.0 | 2.0 / 2.0 | 1.50 | -26 | - |
| signalsmith cheaper preset | snare | +12 | +0.0 | 1.0 / 1.0 | 4.50 | -21 | - |
| signalsmith cheaper preset | hat | -12 | +0.0 | 4.0 / 4.0 | 1.00 | -14 | - |
| signalsmith cheaper preset | hat | -5 | +0.0 | 0.0 / 0.0 | 2.67 | -31 | - |
| signalsmith cheaper preset | hat | -2 | +0.0 | 0.0 / 0.0 | 1.33 | -39 | - |
| signalsmith cheaper preset | hat | +2 | +0.0 | 1.0 / 1.0 | 0.67 | -40 | - |
| signalsmith cheaper preset | hat | +5 | +0.0 | 1.0 / 1.0 | 0.67 | -33 | - |
| signalsmith cheaper preset | hat | +12 | +0.0 | 1.0 / 1.0 | 1.00 | -25 | - |
| signalsmith cheaper preset | tone 440 Hz | -12 | +0.0 | - | - | - | +9.6 |
| signalsmith cheaper preset | tone 440 Hz | -5 | +0.0 | - | - | - | -5.0 |
| signalsmith cheaper preset | tone 440 Hz | -2 | +0.0 | - | - | - | +4.9 |
| signalsmith cheaper preset | tone 440 Hz | +2 | +0.0 | - | - | - | +7.3 |
| signalsmith cheaper preset | tone 440 Hz | +5 | +0.0 | - | - | - | +6.7 |
| signalsmith cheaper preset | tone 440 Hz | +12 | +0.0 | - | - | - | +1.2 |
| signalsmith cheaper preset | drum loop | -12 | +0.0 | 2.8 / 4.0 | 1.72 | -12 | - |
| signalsmith cheaper preset | drum loop | -5 | +0.0 | 0.8 / 3.0 | 2.22 | -22 | - |
| signalsmith cheaper preset | drum loop | -2 | +0.0 | 0.5 / 2.0 | 1.67 | -26 | - |
| signalsmith cheaper preset | drum loop | +2 | +0.0 | 1.0 / 1.0 | 0.94 | -26 | - |
| signalsmith cheaper preset | drum loop | +5 | +0.0 | 1.0 / 1.0 | 0.89 | -25 | - |
| signalsmith cheaper preset | drum loop | +12 | +0.0 | 1.3 / 4.0 | 1.47 | -14 | - |
| signalsmith 20 ms blocks | kick | -12 | +0.0 | 3.0 / 3.0 | 1.00 | -25 | +718.5 |
| signalsmith 20 ms blocks | kick | -5 | +0.0 | 1.0 / 1.0 | 1.00 | -35 | +404.3 |
| signalsmith 20 ms blocks | kick | -2 | +0.0 | 0.0 / 0.0 | 1.50 | -48 | +172.9 |
| signalsmith 20 ms blocks | kick | +2 | +0.0 | 1.0 / 1.0 | 1.00 | -50 | -17.8 |
| signalsmith 20 ms blocks | kick | +5 | +0.0 | 18.0 / 18.0 | 0.50 | -1 | +77.6 |
| signalsmith 20 ms blocks | kick | +12 | +0.0 | 1.0 / 1.0 | 1.00 | -47 | -14.1 |
| signalsmith 20 ms blocks | snare | -12 | +0.0 | 0.0 / 0.0 | 1.50 | -41 | - |
| signalsmith 20 ms blocks | snare | -5 | +0.0 | 0.0 / 0.0 | 1.50 | -44 | - |
| signalsmith 20 ms blocks | snare | -2 | +0.0 | 1.0 / 1.0 | 1.00 | -49 | - |
| signalsmith 20 ms blocks | snare | +2 | +0.0 | 0.0 / 0.0 | 1.00 | -58 | - |
| signalsmith 20 ms blocks | snare | +5 | +0.0 | 1.0 / 1.0 | 1.50 | -49 | - |
| signalsmith 20 ms blocks | snare | +12 | +0.0 | 1.0 / 1.0 | 1.50 | -46 | - |
| signalsmith 20 ms blocks | hat | -12 | +0.0 | 0.0 / 0.0 | 1.33 | -41 | - |
| signalsmith 20 ms blocks | hat | -5 | +0.0 | 0.0 / 0.0 | 1.00 | -49 | - |
| signalsmith 20 ms blocks | hat | -2 | +0.0 | 0.0 / 0.0 | 1.00 | -55 | - |
| signalsmith 20 ms blocks | hat | +2 | +0.0 | 0.0 / 0.0 | 0.67 | -59 | - |
| signalsmith 20 ms blocks | hat | +5 | +0.0 | 1.0 / 1.0 | 1.00 | -52 | - |
| signalsmith 20 ms blocks | hat | +12 | +0.0 | 1.0 / 1.0 | 0.67 | -52 | - |
| signalsmith 20 ms blocks | tone 440 Hz | -12 | +0.0 | - | - | - | -8.7 |
| signalsmith 20 ms blocks | tone 440 Hz | -5 | +0.0 | - | - | - | +39.5 |
| signalsmith 20 ms blocks | tone 440 Hz | -2 | +0.0 | - | - | - | +3.9 |
| signalsmith 20 ms blocks | tone 440 Hz | +2 | +0.0 | - | - | - | -0.2 |
| signalsmith 20 ms blocks | tone 440 Hz | +5 | +0.0 | - | - | - | +0.3 |
| signalsmith 20 ms blocks | tone 440 Hz | +12 | +0.0 | - | - | - | +9.4 |
| signalsmith 20 ms blocks | drum loop | -12 | +0.0 | 0.5 / 1.0 | 1.22 | -25 | - |
| signalsmith 20 ms blocks | drum loop | -5 | +0.0 | 0.3 / 1.0 | 1.47 | -27 | - |
| signalsmith 20 ms blocks | drum loop | -2 | +0.0 | 0.3 / 1.0 | 1.06 | -27 | - |
| signalsmith 20 ms blocks | drum loop | +2 | +0.0 | 0.0 / 0.0 | 0.78 | -27 | - |
| signalsmith 20 ms blocks | drum loop | +5 | +0.0 | 0.8 / 1.0 | 0.92 | -24 | - |
| signalsmith 20 ms blocks | drum loop | +12 | +0.0 | 0.8 / 1.0 | 0.83 | -17 | - |
| timestretch 0.17.0 | kick | -12 | +0.0 | 5.0 / 5.0 | 1.00 | -25 | +77.0 |
| timestretch 0.17.0 | kick | -5 | -1.0 | 4.0 / 4.0 | 0.50 | -63 | +5.6 |
| timestretch 0.17.0 | kick | -2 | -0.2 | 0.0 / 0.0 | 1.00 | -64 | +5.8 |
| timestretch 0.17.0 | kick | +2 | -0.8 | 0.0 / 0.0 | 1.00 | -60 | +5.9 |
| timestretch 0.17.0 | kick | +5 | -0.4 | 0.0 / 0.0 | 1.00 | -58 | +6.0 |
| timestretch 0.17.0 | kick | +12 | +0.0 | 0.0 / 0.0 | 1.00 | -51 | +6.2 |
| timestretch 0.17.0 | snare | -12 | +0.0 | 0.0 / 0.0 | 1.50 | -42 | - |
| timestretch 0.17.0 | snare | -5 | -0.8 | 0.0 / 0.0 | 1.50 | -66 | - |
| timestretch 0.17.0 | snare | -2 | -0.2 | 0.0 / 0.0 | 1.50 | -58 | - |
| timestretch 0.17.0 | snare | +2 | -0.7 | 0.0 / 0.0 | 1.00 | -63 | - |
| timestretch 0.17.0 | snare | +5 | -0.4 | 1.0 / 1.0 | 1.50 | -66 | - |
| timestretch 0.17.0 | snare | +12 | +0.0 | 1.0 / 1.0 | 1.50 | -55 | - |
| timestretch 0.17.0 | hat | -12 | +0.0 | 0.0 / 0.0 | 1.00 | -51 | - |
| timestretch 0.17.0 | hat | -5 | -0.5 | 0.0 / 0.0 | 1.67 | -66 | - |
| timestretch 0.17.0 | hat | -2 | -0.1 | 0.0 / 0.0 | 1.33 | -66 | - |
| timestretch 0.17.0 | hat | +2 | -0.5 | 0.0 / 0.0 | 1.00 | -67 | - |
| timestretch 0.17.0 | hat | +5 | -0.2 | 0.0 / 0.0 | 0.67 | -71 | - |
| timestretch 0.17.0 | hat | +12 | +0.0 | 0.0 / 0.0 | 0.67 | -68 | - |
| timestretch 0.17.0 | tone 440 Hz | -12 | +0.0 | - | - | - | -0.0 |
| timestretch 0.17.0 | tone 440 Hz | -5 | -1.5 | - | - | - | +0.0 |
| timestretch 0.17.0 | tone 440 Hz | -2 | -0.3 | - | - | - | +0.0 |
| timestretch 0.17.0 | tone 440 Hz | +2 | -1.2 | - | - | - | +0.0 |
| timestretch 0.17.0 | tone 440 Hz | +5 | -0.6 | - | - | - | +0.0 |
| timestretch 0.17.0 | tone 440 Hz | +12 | +0.0 | - | - | - | -0.0 |
| timestretch 0.17.0 | drum loop | -12 | +0.0 | 1.0 / 3.0 | 1.94 | -30 | - |
| timestretch 0.17.0 | drum loop | -5 | -3.7 | 1.3 / 2.0 | 1.56 | -28 | - |
| timestretch 0.17.0 | drum loop | -2 | -0.8 | 0.0 / 0.0 | 1.36 | -27 | - |
| timestretch 0.17.0 | drum loop | +2 | -3.0 | 0.8 / 2.0 | 0.94 | -26 | - |
| timestretch 0.17.0 | drum loop | +5 | -1.6 | 0.5 / 1.0 | 0.94 | -24 | - |
| timestretch 0.17.0 | drum loop | +12 | +0.0 | 1.0 / 2.0 | 0.78 | -18 | - |
| wsola 0.3.0 | kick | -12 | +10.0 | 17.0 / 17.0 | 1.50 | -55 | +198.7 |
| wsola 0.3.0 | kick | -5 | +10.0 | 18.0 / 18.0 | 1.00 | -40 | +9.1 |
| wsola 0.3.0 | kick | -2 | +10.0 | 12.0 / 12.0 | 1.50 | -216 | +7.0 |
| wsola 0.3.0 | kick | +2 | -5.0 | 9.0 / 9.0 | 1.00 | -216 | +4.6 |
| wsola 0.3.0 | kick | +5 | -5.0 | 6.0 / 6.0 | 1.00 | -217 | +3.9 |
| wsola 0.3.0 | kick | +12 | -20.0 | 26.0 / 26.0 | 1.00 | -217 | +2.3 |
| wsola 0.3.0 | snare | -12 | +20.0 | 17.0 / 17.0 | 4.00 | -106 | - |
| wsola 0.3.0 | snare | -5 | +5.0 | 14.0 / 14.0 | 1.50 | -222 | - |
| wsola 0.3.0 | snare | -2 | +5.0 | 13.0 / 13.0 | 1.50 | -223 | - |
| wsola 0.3.0 | snare | +2 | +5.0 | 10.0 / 10.0 | 1.50 | -224 | - |
| wsola 0.3.0 | snare | +5 | +5.0 | 7.0 / 7.0 | 1.00 | -224 | - |
| wsola 0.3.0 | snare | +12 | -10.0 | 25.0 / 25.0 | 1.00 | -226 | - |
| wsola 0.3.0 | hat | -12 | +20.0 | 17.0 / 17.0 | 1.00 | -112 | - |
| wsola 0.3.0 | hat | -5 | +5.0 | 14.0 / 14.0 | 1.00 | -221 | - |
| wsola 0.3.0 | hat | -2 | +5.0 | 13.0 / 13.0 | 1.00 | -223 | - |
| wsola 0.3.0 | hat | +2 | +5.0 | 10.0 / 10.0 | 1.00 | -224 | - |
| wsola 0.3.0 | hat | +5 | +5.0 | 7.0 / 7.0 | 0.67 | -224 | - |
| wsola 0.3.0 | hat | +12 | -10.0 | 25.0 / 25.0 | 0.67 | -226 | - |
| wsola 0.3.0 | tone 440 Hz | -12 | +20.0 | - | - | - | +0.1 |
| wsola 0.3.0 | tone 440 Hz | -5 | +5.0 | - | - | - | +0.0 |
| wsola 0.3.0 | tone 440 Hz | -2 | +5.0 | - | - | - | -0.0 |
| wsola 0.3.0 | tone 440 Hz | +2 | +5.0 | - | - | - | -0.0 |
| wsola 0.3.0 | tone 440 Hz | +5 | +5.0 | - | - | - | -0.0 |
| wsola 0.3.0 | tone 440 Hz | +12 | -10.0 | - | - | - | -0.0 |
| wsola 0.3.0 | drum loop | -12 | +20.0 | 14.7 / 19.0 | 1.89 | -6 | - |
| wsola 0.3.0 | drum loop | -5 | +5.0 | 12.1 / 16.0 | 1.58 | -16 | - |
| wsola 0.3.0 | drum loop | -2 | +5.0 | 11.2 / 14.0 | 1.33 | -18 | - |
| wsola 0.3.0 | drum loop | +2 | +5.0 | 8.8 / 13.0 | 1.06 | -26 | - |
| wsola 0.3.0 | drum loop | +5 | +5.0 | 8.8 / 13.0 | 0.81 | -25 | - |
| wsola 0.3.0 | drum loop | +12 | -10.0 | 10.9 / 25.0 | 0.86 | -0 | - |

## Speed (release build, 2 s drum loop, mean of 20 runs; real-time factor = processing time / audio time)

| backend | operation | time (ms) | real-time factor |
|---|---|---|---|
| signalsmith default preset | stretch 1.25x | 13.30 | 0.0053 |
| signalsmith default preset | pitch +5 | 18.20 | 0.0073 |
| signalsmith cheaper preset | stretch 1.25x | 9.47 | 0.0038 |
| signalsmith cheaper preset | pitch +5 | 12.80 | 0.0051 |
| signalsmith 20 ms blocks | stretch 1.25x | 12.39 | 0.0050 |
| signalsmith 20 ms blocks | pitch +5 | 17.09 | 0.0068 |
| timestretch 0.17.0 | stretch 1.25x | 43.08 | 0.0172 |
| timestretch 0.17.0 | pitch +5 | 40.29 | 0.0161 |
| wsola 0.3.0 | stretch 1.25x | 71.18 | 0.0285 |
| wsola 0.3.0 | pitch +5 | 89.00 | 0.0356 |

signalsmith-stretch latency at 48 kHz (default preset): input 2880 frames, output 2880 frames
