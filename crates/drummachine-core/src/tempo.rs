//! Tempo detection: the BPM of a sound that has a beat (a loop, a break, a song), in pure Rust.
//!
//! The sound is mixed to mono and cut into overlapping frames. A spectral-flux onset envelope (the rise of the log spectrum from one
//! frame to the next, minus its local mean) says when something starts. The envelope's autocorrelation says how well it repeats at each
//! lag, and a comb over the lags that are whole multiples of a beat scores every tempo from 50 to 220 BPM in steps of 0.1. The best
//! score, weighted by a mild preference for tempos near 120, is folded by octaves into 70 to 180 BPM, and a double tempo is taken when
//! the sound repeats nearly as well at twice the speed (a click train at 174 BPM also repeats at 87). The confidence says how clearly
//! one tempo stands out, 0 (no beat) to 1 (a click track). A sound that is 4, 8, 16 or 32 beats long is taken as a loop cut to the
//! beat, and its tempo is read from its length.

use std::f32::consts::TAU;
use weirdnet_media::waveform::Waveform;

/// The slowest tempo detection reports; slower beats are doubled into the range.
pub const MIN_BPM: f64 = 70.0;
/// The fastest tempo detection reports; faster beats are halved into the range.
pub const MAX_BPM: f64 = 180.0;
/// Sounds shorter than this (seconds) are never analysed: a drum hit or a short sample has no tempo.
pub const MIN_SECS: f64 = 2.0;
/// At most this much of a sound (seconds, from its start) is analysed.
const MAX_SECS: f64 = 90.0;
/// Confidence from which a detected tempo is applied without asking.
pub const CONFIDENT: f32 = 0.4;
/// Confidence from which a detected tempo is worth offering. Below it there is no beat to speak of.
pub const WORTH_OFFERING: f32 = 0.15;

/// The search range before folding, and its step.
const SEARCH: (f64, f64) = (50.0, 220.0);
const STEP: f64 = 0.1;
/// How many beats the comb looks across at most, and the longest lag (seconds) of the autocorrelation.
const COMB_BEATS: usize = 8;
const MAX_LAG_SECS: f64 = 12.0;
/// The tempo the preference leans to, and how wide it is (octaves).
const PRIOR_CENTRE: f64 = 120.0;
const PRIOR_WIDTH: f64 = 1.2;
/// A tempo twice the best one wins when its comb score is at least this share of it.
const DOUBLE_SHARE: f64 = 0.92;

/// What detection found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoEstimate {
    /// Beats per minute, folded into [`MIN_BPM`] to [`MAX_BPM`], to 0.1.
    pub bpm: f64,
    /// 0 to 1: how clearly the sound has one tempo. At least [`CONFIDENT`] is safe to apply; below [`WORTH_OFFERING`] there is no beat.
    pub confidence: f32,
}

/// A tempo as it is shown and set: a whole number when it is within 0.25 of one, else to one decimal.
pub fn round_bpm(bpm: f64) -> f64 {
    let whole = bpm.round();
    if (bpm - whole).abs() <= 0.25 { whole } else { (bpm * 10.0).round() / 10.0 }
}

/// Finds the tempo of `wave`, or None when it is too short ([`MIN_SECS`]), silent or has no onsets at all.
pub fn detect(wave: &Waveform) -> Option<TempoEstimate> {
    let rate = wave.sample_rate();
    if wave.duration_secs() < MIN_SECS || rate == 0 {
        return None;
    }
    let mono = mono(wave, (MAX_SECS * f64::from(rate)) as usize);
    let (env, env_rate) = onset_envelope(&mono, rate)?;
    let acf = autocorrelation(&env, env_rate)?;
    let mut estimate = pick(&acf, env_rate)?;
    let snapped = loop_tempo(estimate.bpm, wave.duration_secs());
    if (MIN_BPM..=MAX_BPM).contains(&snapped) {
        estimate.bpm = snapped;
    }
    Some(estimate)
}

/// A sound that is 4, 8, 16 or 32 beats long (within 1%) is a loop cut to the beat: its tempo is its length over its beats, exactly.
fn loop_tempo(bpm: f64, secs: f64) -> f64 {
    let beats = secs * bpm / 60.0;
    match [4.0, 8.0, 16.0, 32.0].into_iter().find(|n| (beats - n).abs() / n < 0.01) {
        Some(n) => ((60.0 * n / secs) * 10.0).round() / 10.0,
        None => bpm,
    }
}

fn mono(wave: &Waveform, max_frames: usize) -> Vec<f32> {
    let ch = usize::from(wave.channels()).max(1);
    wave.samples().chunks_exact(ch).take(max_frames).map(|f| f.iter().sum::<f32>() / ch as f32).collect()
}

/// A radix-2 FFT of a fixed size.
struct Fft {
    n: usize,
    cos: Vec<f32>,
    sin: Vec<f32>,
    rev: Vec<usize>,
}

impl Fft {
    fn new(n: usize) -> Fft {
        let bits = n.trailing_zeros();
        let rev = (0..n).map(|i| i.reverse_bits() >> (usize::BITS - bits)).collect();
        let cos = (0..n / 2).map(|k| (TAU * k as f32 / n as f32).cos()).collect();
        let sin = (0..n / 2).map(|k| -(TAU * k as f32 / n as f32).sin()).collect();
        Fft { n, cos, sin, rev }
    }

    fn run(&self, re: &mut [f32], im: &mut [f32]) {
        for (i, &j) in self.rev.iter().enumerate() {
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= self.n {
            let (half, stride) = (len / 2, self.n / len);
            for start in (0..self.n).step_by(len) {
                for k in 0..half {
                    let (c, s) = (self.cos[k * stride], self.sin[k * stride]);
                    let (a, b) = (start + k, start + k + half);
                    let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                    re[b] = re[a] - tr;
                    im[b] = im[a] - ti;
                    re[a] += tr;
                    im[a] += ti;
                }
            }
            len *= 2;
        }
    }
}

/// The onset strength per frame and the frames per second, or None when nothing in the sound starts.
fn onset_envelope(mono: &[f32], rate: u32) -> Option<(Vec<f32>, f64)> {
    let n = ((f64::from(rate) * 0.023) as usize).next_power_of_two().clamp(256, 2048);
    let hop = n / 4;
    if mono.len() < n + hop * 8 {
        return None;
    }
    let fft = Fft::new(n);
    let window: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos()).collect();
    let bins = (n / 2).min((n as f32 * 8000.0 / rate as f32) as usize).max(8);
    let scale = 4.0 / n as f32;
    let (mut re, mut im) = (vec![0.0f32; n], vec![0.0f32; n]);
    let mut previous = vec![0.0f32; bins];
    let mut flux = Vec::with_capacity(mono.len() / hop);
    for start in (0..=mono.len() - n).step_by(hop) {
        for ((r, m), w) in re.iter_mut().zip(&mono[start..start + n]).zip(&window) {
            *r = m * w;
        }
        im.fill(0.0);
        fft.run(&mut re, &mut im);
        let mut sum = 0.0;
        for ((r, i), p) in re.iter().zip(&im).zip(previous.iter_mut()) {
            let level = (1.0 + 30.0 * r.hypot(*i) * scale).ln();
            sum += (level - *p).max(0.0);
            *p = level;
        }
        flux.push(sum);
    }
    flux[0] = 0.0; // the first frame compares with silence
    let env_rate = f64::from(rate) / hop as f64;
    // minus the local mean (about half a second), then only what rises above it, lightly smoothed
    let half = (env_rate * 0.25) as usize;
    let mut prefix = vec![0.0f64; flux.len() + 1];
    for (i, v) in flux.iter().enumerate() {
        prefix[i + 1] = prefix[i] + f64::from(*v);
    }
    let lifted: Vec<f32> = (0..flux.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(half), (i + half + 1).min(flux.len()));
            let mean = (prefix[hi] - prefix[lo]) / (hi - lo) as f64;
            (f64::from(flux[i]) - mean).max(0.0) as f32
        })
        .collect();
    let smooth: Vec<f32> = (0..lifted.len())
        .map(|i| {
            let at = |j: isize| lifted.get(usize::try_from(j).unwrap_or(usize::MAX)).copied().unwrap_or(0.0);
            0.25 * at(i as isize - 1) + 0.5 * lifted[i] + 0.25 * at(i as isize + 1)
        })
        .collect();
    let energy: f32 = smooth.iter().map(|v| v * v).sum();
    (energy > 1e-6).then_some((smooth, env_rate))
}

/// The envelope's autocorrelation, unbiased and divided by its value at lag 0.
fn autocorrelation(env: &[f32], env_rate: f64) -> Option<Vec<f32>> {
    let max_lag = ((env_rate * MAX_LAG_SECS) as usize).min(env.len() / 2);
    if (max_lag as f64) < env_rate * 60.0 / SEARCH.1 * 2.0 {
        return None;
    }
    let zero = env.iter().map(|v| v * v).sum::<f32>() / env.len() as f32;
    let acf = (0..=max_lag)
        .map(|lag| {
            let sum: f32 = env.iter().zip(&env[lag..]).map(|(a, b)| a * b).sum();
            sum / (env.len() - lag) as f32 / zero
        })
        .collect();
    Some(acf)
}

fn at(acf: &[f32], lag: f64) -> f32 {
    let i = lag.floor() as usize;
    let f = (lag - lag.floor()) as f32;
    match (acf.get(i), acf.get(i + 1)) {
        (Some(a), Some(b)) => a * (1.0 - f) + b * f,
        _ => 0.0,
    }
}

/// How well the envelope repeats at whole multiples of a beat at `bpm`: the mean autocorrelation there. 0 when fewer than two
/// beats fit.
fn comb(acf: &[f32], env_rate: f64, bpm: f64) -> f64 {
    let beat = env_rate * 60.0 / bpm;
    let max = (acf.len() - 1) as f64;
    let beats = ((max / beat) as usize).min(COMB_BEATS);
    if beats < 2 {
        return 0.0;
    }
    let weight = |k: usize| 1.0 / (k as f64).sqrt();
    (1..=beats).map(|k| weight(k) * f64::from(at(acf, beat * k as f64))).sum::<f64>() / (1..=beats).map(weight).sum::<f64>()
}

fn prior(bpm: f64) -> f64 {
    let octaves = (bpm / PRIOR_CENTRE).log2() / PRIOR_WIDTH;
    (-0.5 * octaves * octaves).exp()
}

/// The best tempo within 1.5% of `bpm`, at 0.05 BPM.
fn refine(acf: &[f32], env_rate: f64, bpm: f64) -> f64 {
    let steps = (bpm * 0.015 / 0.05) as i32;
    (-steps..=steps).map(|i| bpm + f64::from(i) * 0.05).max_by(|a, b| comb(acf, env_rate, *a).total_cmp(&comb(acf, env_rate, *b))).unwrap_or(bpm)
}

fn pick(acf: &[f32], env_rate: f64) -> Option<TempoEstimate> {
    let count = ((SEARCH.1 - SEARCH.0) / STEP) as usize + 1;
    let scores: Vec<(f64, f64)> = (0..count).map(|i| SEARCH.0 + i as f64 * STEP).map(|b| (b, comb(acf, env_rate, b))).collect();
    let (best, raw) = scores.iter().copied().max_by(|a, b| (a.1 * prior(a.0)).total_cmp(&(b.1 * prior(b.0))))?;
    if raw <= 0.0 {
        return None;
    }
    let mut bpm = best;
    while bpm < MIN_BPM {
        bpm *= 2.0;
    }
    while bpm > MAX_BPM {
        bpm /= 2.0;
    }
    bpm = refine(acf, env_rate, bpm);
    if bpm * 2.0 <= MAX_BPM + 1.0 && comb(acf, env_rate, bpm * 2.0) >= DOUBLE_SHARE * comb(acf, env_rate, bpm) {
        bpm = refine(acf, env_rate, bpm * 2.0);
    }
    let bpm = (bpm * 10.0).round() / 10.0;
    let confidence = confidence(&scores, bpm, comb(acf, env_rate, bpm));
    Some(TempoEstimate { bpm, confidence })
}

/// How clearly `bpm` stands out: its comb score against the best score of tempos that are not it, nor an octave, a triplet
/// or a fifth of it (those repeat with it), and against the average score of every tempo.
fn confidence(scores: &[(f64, f64)], bpm: f64, own: f64) -> f32 {
    let related = |b: f64| {
        let r = (b / bpm).log2().abs();
        [0.0, 1.0, 2.0, 3.0].iter().any(|o| (r - o).abs() < 0.05)
            || [1.5f64, 3.0, 4.0 / 3.0, 2.0 / 3.0, 3.0 / 4.0]
                .iter()
                .any(|ratio| (b / bpm / ratio).log2().abs() < 0.03 || (bpm / b / ratio).log2().abs() < 0.03)
    };
    let rival = scores.iter().filter(|(b, _)| !related(*b)).map(|(_, s)| *s).fold(0.0, f64::max);
    let mean = scores.iter().map(|(_, s)| *s).sum::<f64>() / scores.len() as f64;
    let strength = ((own - mean) / (1.0 - mean).max(0.1)).clamp(0.0, 1.0);
    let distinct = if own > 0.0 { (1.0 - rival / own).clamp(0.0, 1.0) } else { 0.0 };
    (strength * (0.4 + 0.6 * distinct)) as f32
}
