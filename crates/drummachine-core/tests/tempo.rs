//! Tempo detection on synthetic beats: click trains, drum patterns, and the half and double tempo traps. The sounds are noise bursts
//! from a fixed generator, so every run hears the same thing.

use drummachine_core::tempo::{CONFIDENT, MAX_BPM, MIN_BPM, WORTH_OFFERING, detect, round_bpm};
use weirdnet_media::waveform::Waveform;

/// A fixed noise source.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 8_388_608.0 - 1.0
    }
}

/// A sound being laid down hit by hit.
struct Track {
    rate: u32,
    samples: Vec<f32>,
    noise: Noise,
}

impl Track {
    fn new(rate: u32, secs: f64) -> Track {
        Track { rate, samples: vec![0.0; (secs * f64::from(rate)) as usize], noise: Noise(4242) }
    }

    /// A decaying noise burst of `amp` at `secs`, lasting about `ms` (a short one is a click or a hat, a long one a kick or snare).
    fn hit(&mut self, secs: f64, amp: f32, ms: f64) {
        let start = (secs * f64::from(self.rate)).round() as usize;
        let len = (ms / 1000.0 * f64::from(self.rate)) as usize;
        let decay = (-6.0f32 / len as f32).exp();
        let mut a = amp;
        let mut low = 0.0f32;
        for i in 0..len {
            let Some(s) = self.samples.get_mut(start + i) else { return };
            // a kick is the noise smeared low; the short ones stay bright
            let n = self.noise.next();
            low += (n - low) * if ms > 60.0 { 0.05 } else { 1.0 };
            *s += low * a * if ms > 60.0 { 4.0 } else { 1.0 };
            a *= decay;
        }
    }

    fn wave(&self) -> Waveform {
        Waveform::new(self.rate, 1, self.samples.clone()).unwrap()
    }
}

/// A click every beat.
fn clicks(bpm: f64, secs: f64, rate: u32) -> Waveform {
    let mut t = Track::new(rate, secs);
    let beat = 60.0 / bpm;
    let mut k = 0.0;
    while k * beat < secs - 0.1 {
        t.hit(k * beat, 0.8, 8.0);
        k += 1.0;
    }
    t.wave()
}

/// Kick on 1 and 3, snare on 2 and 4, hats on the eighths at `hat` of the volume of the beats.
fn pattern(bpm: f64, bars: usize, hat: f32, rate: u32) -> Waveform {
    let beat = 60.0 / bpm;
    let mut t = Track::new(rate, beat * 4.0 * bars as f64);
    for bar in 0..bars {
        for b in 0..4 {
            let at = (bar * 4 + b) as f64 * beat;
            if b % 2 == 0 {
                t.hit(at, 0.9, 120.0);
            } else {
                t.hit(at, 0.6, 90.0);
            }
            t.hit(at, hat * 0.5, 15.0);
            t.hit(at + beat / 2.0, hat * 0.5, 15.0);
        }
    }
    t.wave()
}

fn assert_tempo(w: &Waveform, want: f64, within: f64) -> f32 {
    let e = detect(w).expect("a tempo");
    assert!((e.bpm - want).abs() <= within, "wanted {want} BPM, found {} (confidence {:.2})", e.bpm, e.confidence);
    e.confidence
}

#[test]
fn click_trains_at_common_tempos() {
    for bpm in [90.0, 120.0, 128.0, 174.0] {
        let confidence = assert_tempo(&clicks(bpm, 20.0, 22_050), bpm, 0.5);
        assert!(confidence >= CONFIDENT, "{bpm} BPM: confidence {confidence}");
    }
}

#[test]
fn tempos_with_a_decimal_and_the_ends_of_the_range() {
    for bpm in [117.5, 93.7, 133.3, 70.0, 72.0, 165.0, 178.0, 180.0] {
        assert_tempo(&clicks(bpm, 20.0, 44_100), bpm, 0.5);
    }
}

#[test]
fn stereo_at_48k() {
    let mono = clicks(100.0, 20.0, 48_000);
    let stereo: Vec<f32> = mono.samples().iter().flat_map(|s| [*s, *s * 0.5]).collect();
    assert_tempo(&Waveform::new(48_000, 2, stereo).unwrap(), 100.0, 0.5);
}

/// Half and double tempo traps: a slow pulse is doubled into the range, a fast one halved, and a pulse that really is at twice a
/// slower one's speed is not mistaken for the slower one.
#[test]
fn half_and_double_tempo() {
    assert_tempo(&clicks(60.0, 20.0, 22_050), 120.0, 0.5);
    assert_tempo(&clicks(240.0, 20.0, 22_050), 120.0, 0.5);
    assert_tempo(&clicks(35.0, 30.0, 22_050), 70.0, 0.5);
    // 174 also repeats at 87: the beat is the faster one
    assert_tempo(&clicks(174.0, 20.0, 22_050), 174.0, 0.5);
}

/// Hats on the eighths make a pulse at twice the beat. Soft hats under a kick and snare leave the beat where it is.
#[test]
fn eighth_hats_do_not_double_the_beat() {
    assert_tempo(&pattern(90.0, 8, 0.3, 22_050), 90.0, 0.5);
    assert_tempo(&pattern(90.0, 8, 0.6, 22_050), 90.0, 0.5);
    assert_tempo(&pattern(100.0, 8, 0.6, 22_050), 100.0, 0.5);
    assert_tempo(&pattern(80.0, 8, 0.0, 22_050), 80.0, 0.5);
}

/// Hats on every eighth also make every three eighths a hit: 170 is not 113.3 (two thirds of it).
#[test]
fn eighth_hats_do_not_give_two_thirds() {
    assert_tempo(&pattern(170.0, 8, 0.5, 22_050), 170.0, 0.5);
    assert_tempo(&pattern(128.0, 8, 0.6, 22_050), 128.0, 0.5);
}

#[test]
fn a_loud_downbeat_does_not_slow_the_beat() {
    for bpm in [128.0, 100.0] {
        let mut t = Track::new(22_050, 25.0);
        let beat = 60.0 / bpm;
        let mut k = 0;
        while f64::from(k) * beat < 24.5 {
            t.hit(f64::from(k) * beat, if k % 4 == 0 { 0.9 } else { 0.25 }, 10.0);
            k += 1;
        }
        assert_tempo(&t.wave(), bpm, 0.5);
    }
}

#[test]
fn a_beat_over_a_drone_and_noise_after_a_silent_start() {
    let mut t = Track::new(48_000, 20.0);
    let mut n = Noise(77);
    for (i, s) in t.samples.iter_mut().enumerate() {
        *s = n.next() * 0.05 + 0.2 * (i as f32 * 0.0577).sin();
    }
    for k in 0..30 {
        t.hit(3.0 + f64::from(k) * 60.0 / 122.0, 0.6, 20.0);
    }
    assert_tempo(&t.wave(), 122.0, 0.5);
}

/// A drum loop cut to its bars: its tempo is read from its length, so it is exact.
#[test]
fn a_loop_cut_to_the_beat_is_exact() {
    assert_tempo(&pattern(120.0, 2, 0.5, 44_100), 120.0, 0.05);
    assert_tempo(&pattern(174.0, 2, 0.5, 44_100), 174.0, 0.05);
    assert_tempo(&pattern(90.0, 2, 0.5, 44_100), 90.0, 0.05);
    assert_tempo(&pattern(100.0, 4, 0.5, 44_100), 100.0, 0.05);
}

#[test]
fn the_result_is_always_in_range() {
    for bpm in [51.0, 58.0, 66.0, 79.0, 95.0, 110.0, 148.0, 190.0, 205.0, 230.0] {
        let e = detect(&clicks(bpm, 20.0, 22_050)).expect("a tempo");
        assert!((MIN_BPM..=MAX_BPM).contains(&e.bpm), "{bpm} gave {}", e.bpm);
    }
}

#[test]
fn no_beat_means_no_confidence() {
    let mut t = Track::new(22_050, 20.0);
    let mut n = Noise(9);
    t.samples.iter_mut().for_each(|s| *s = n.next() * 0.3);
    let steady = detect(&t.wave()).map_or(0.0, |e| e.confidence);
    assert!(steady < WORTH_OFFERING, "noise: {steady}");
    // hits at random times
    let mut t = Track::new(22_050, 20.0);
    let mut n = Noise(5);
    let mut at = 0.2;
    while at < 19.0 {
        t.hit(at, 0.8, 8.0);
        at += 0.25 + (f64::from(n.next()) + 1.0) * 0.4;
    }
    let random = detect(&t.wave()).map_or(0.0, |e| e.confidence);
    assert!(random < WORTH_OFFERING, "random hits: {random}");
}

#[test]
fn a_drum_hit_or_silence_has_no_tempo() {
    let mut t = Track::new(22_050, 3.0);
    t.hit(0.5, 0.9, 120.0);
    assert!(detect(&t.wave()).is_none_or(|e| e.confidence < WORTH_OFFERING));
    assert!(detect(&Waveform::silence(44_100, 2, 44_100 * 10).unwrap()).is_none());
    // a short sound is never analysed
    assert!(detect(&clicks(120.0, 1.5, 22_050)).is_none());
}

#[test]
fn tempos_are_rounded_to_a_whole_number_or_a_tenth() {
    assert_eq!(round_bpm(124.0), 124.0);
    assert_eq!(round_bpm(123.85), 124.0);
    assert_eq!(round_bpm(124.2), 124.0);
    assert_eq!(round_bpm(124.31), 124.3);
    assert_eq!(round_bpm(92.66), 92.7);
    assert_eq!(round_bpm(120.04), 120.0);
}
