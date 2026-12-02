//! Spike 3: stretch and pitch backends on drum material. signalsmith-stretch, timestretch and wsola (plus a resample for
//! pitch). The material is synthetic (no recordings), the measures are objective (length, pitch, onset timing, attack rise
//! time, pre-echo, spectrum, speed). Nothing here is judged by ear: that part is left to a person. Spike code, not shipped.
use rustfft::{num_complex::Complex, FftPlanner};
use std::time::Instant;

const SR: u32 = 48_000;
const SRF: f32 = SR as f32;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn lead(x: Vec<f32>, lead_s: f32, tail_s: f32) -> Vec<f32> {
    let mut v = vec![0.0; (lead_s * SRF) as usize];
    v.extend(x);
    v.extend(vec![0.0; (tail_s * SRF) as usize]);
    v
}

fn kick() -> Vec<f32> {
    let n = (0.4 * SRF) as usize;
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SRF;
            let f = 50.0 + 120.0 * (-t / 0.03).exp();
            ph += 2.0 * std::f32::consts::PI * f / SRF;
            ph.sin() * (-t / 0.12).exp() * 0.9
        })
        .collect()
}
fn snare() -> Vec<f32> {
    let mut r = Rng(0x1234_5678_9abc_def1);
    let n = (0.3 * SRF) as usize;
    let mut prev = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / SRF;
            let w = r.next();
            let hp = w - prev; // crude high-pass
            prev = w;
            (hp * 0.5 * (-t / 0.06).exp() + (2.0 * std::f32::consts::PI * 190.0 * t).sin() * 0.5 * (-t / 0.05).exp()) * 0.9
        })
        .collect()
}
fn hat() -> Vec<f32> {
    let mut r = Rng(0x0fed_cba9_8765_4321);
    let n = (0.12 * SRF) as usize;
    let mut prev = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / SRF;
            let w = r.next();
            let hp = w - prev;
            prev = w;
            hp * 0.6 * (-t / 0.015).exp()
        })
        .collect()
}
fn tone() -> Vec<f32> {
    (0..SR as usize).map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / SRF).sin() * 0.7).collect()
}
fn mix(into: &mut [f32], at_s: f32, s: &[f32]) {
    let o = (at_s * SRF) as usize;
    for (i, v) in s.iter().enumerate() {
        if o + i < into.len() {
            into[o + i] += v;
        }
    }
}
/// 2 s at 120 BPM: kick on 1 and 3, snare on 2 and 4, hats on the eighths. Starts 50 ms in.
fn drum_loop() -> Vec<f32> {
    let mut v = vec![0.0; (2.5 * SRF) as usize];
    let (k, s, h) = (kick(), snare(), hat());
    for b in 0..4 {
        let t = 0.05 + b as f32 * 0.5;
        mix(&mut v, t, if b % 2 == 0 { &k } else { &s });
    }
    for e in 0..8 {
        mix(&mut v, 0.05 + e as f32 * 0.25, &h);
    }
    let peak = v.iter().fold(0.0f32, |a, b| a.max(b.abs()));
    v.iter_mut().for_each(|x| *x *= 0.9 / peak);
    v
}

// ---------------------------------------------------------------- measures
/// Positive spectral flux, one value per millisecond (256-sample Hann frames, 1 ms hop).
fn flux(x: &[f32]) -> Vec<f32> {
    let n = 256;
    let fft = FftPlanner::new().plan_fft_forward(n);
    let mut prev = vec![0.0f32; n / 2];
    let mut out = Vec::new();
    let mut p = 0;
    while p + n <= x.len() {
        let mut buf: Vec<Complex<f32>> = (0..n).map(|i| Complex::new(x[p + i] * (0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()), 0.0)).collect();
        fft.process(&mut buf);
        let mut f = 0.0;
        for k in 0..n / 2 {
            let m = buf[k].norm();
            f += (m - prev[k]).max(0.0);
            prev[k] = m;
        }
        out.push(f);
        p += 48;
    }
    out
}
fn argmax(v: &[f32], from: usize, to: usize) -> usize {
    (from..to.min(v.len())).max_by(|&a, &b| v[a].partial_cmp(&v[b]).unwrap()).unwrap_or(from)
}
/// Full width at half maximum (ms) of the flux peak at `k`.
fn fwhm(v: &[f32], k: usize) -> f32 {
    let h = v[k] * 0.5;
    let (mut a, mut b) = (k, k);
    while a > 0 && v[a - 1] >= h {
        a -= 1;
    }
    while b + 1 < v.len() && v[b + 1] >= h {
        b += 1;
    }
    (b - a + 1) as f32
}

fn peak_hz(x: &[f32], from_s: f32, to_s: f32) -> f32 {
    let a = (from_s * SRF) as usize;
    let b = ((to_s * SRF) as usize).min(x.len());
    if b <= a + 256 {
        return f32::NAN;
    }
    let n = 1 << 18;
    let mut buf: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); n];
    let len = b - a;
    for i in 0..len {
        let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / len as f32).cos();
        buf[i] = Complex::new(x[a + i] * w, 0.0);
    }
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    let mags: Vec<f32> = buf[..n / 2].iter().map(|c| c.norm()).collect();
    let lo = (30.0 / SRF * n as f32) as usize;
    let k = (lo..n / 2).max_by(|&i, &j| mags[i].partial_cmp(&mags[j]).unwrap()).unwrap();
    let (l, m, r) = (mags[k - 1].ln(), mags[k].ln(), mags[k + 1].ln());
    let d = 0.5 * (l - r) / (l - 2.0 * m + r);
    (k as f32 + d) * SRF / n as f32
}
fn cents(measured: f32, expected: f32) -> f32 {
    1200.0 * (measured / expected).log2()
}
/// Mean log spectrum in 1/3-octave bands (dB) over the whole signal.
fn band_spectrum(x: &[f32]) -> Vec<f32> {
    let n = 2048;
    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(n);
    let mut acc = vec![0.0f32; n / 2];
    let mut frames = 0;
    let mut p = 0;
    while p + n <= x.len() {
        let mut buf: Vec<Complex<f32>> = (0..n).map(|i| Complex::new(x[p + i] * (0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()), 0.0)).collect();
        fft.process(&mut buf);
        for k in 0..n / 2 {
            acc[k] += buf[k].norm_sqr();
        }
        frames += 1;
        p += n / 2;
    }
    let mut bands = Vec::new();
    let mut f = 100.0f32;
    while f * 1.26 < 16000.0 {
        let (a, b) = ((f / SRF * n as f32) as usize, (f * 1.26 / SRF * n as f32) as usize);
        let e: f32 = acc[a..b.max(a + 1)].iter().sum::<f32>() / (frames.max(1) as f32 * (b.max(a + 1) - a) as f32);
        bands.push(10.0 * e.max(1e-20).log10());
        f *= 1.26;
    }
    bands
}
fn spectral_distance_db(a: &[f32], b: &[f32]) -> f32 {
    let (sa, sb) = (band_spectrum(a), band_spectrum(b));
    (sa.iter().zip(&sb).map(|(x, y)| (x - y).powi(2)).sum::<f32>() / sa.len() as f32).sqrt()
}

// ---------------------------------------------------------------- backends
#[derive(Clone, Copy, PartialEq)]
enum Backend {
    Signalsmith,
    SignalsmithCheaper,
    SignalsmithShort,
    Timestretch,
    Wsola,
}
impl Backend {
    fn slug(self) -> &'static str {
        match self {
            Backend::Signalsmith => "signalsmith-default",
            Backend::SignalsmithCheaper => "signalsmith-cheaper",
            Backend::SignalsmithShort => "signalsmith-20ms",
            Backend::Timestretch => "timestretch",
            Backend::Wsola => "wsola",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Backend::Signalsmith => "signalsmith default preset",
            Backend::SignalsmithCheaper => "signalsmith cheaper preset",
            Backend::SignalsmithShort => "signalsmith 20 ms blocks",
            Backend::Timestretch => "timestretch 0.17.0",
            Backend::Wsola => "wsola 0.3.0",
        }
    }
}

/// Faster (tempo > 1) is shorter. Pitch unchanged.
fn stretch(b: Backend, x: &[f32], tempo: f32) -> Vec<f32> {
    match b {
        Backend::Signalsmith | Backend::SignalsmithCheaper | Backend::SignalsmithShort => {
            let mut s = sig(b);
            let mut out = vec![0.0; (x.len() as f32 / tempo).round() as usize];
            s.exact(x, &mut out);
            out
        }
        Backend::Timestretch => {
            use timestretch::{render, Parameters, SessionConfig, TempoRate};
            render(
                x,
                SessionConfig { source_sample_rate: SR, output_sample_rate: SR, channels: 1, parameters: Parameters::keylock(TempoRate::new(tempo as f64).unwrap()), ..SessionConfig::default() },
            )
            .unwrap()
            .samples
        }
        Backend::Wsola => ws(x, tempo),
    }
}

fn resample(x: &[f32], ratio: f32) -> Vec<f32> {
    // ratio > 1: fewer samples (higher pitch when played at the same rate). Cubic Hermite.
    let n = (x.len() as f32 / ratio) as usize;
    (0..n)
        .map(|i| {
            let p = i as f32 * ratio;
            let k = p as usize;
            let f = p - k as f32;
            let g = |j: isize| x[(k as isize + j).clamp(0, x.len() as isize - 1) as usize];
            let (y0, y1, y2, y3) = (g(-1), g(0), g(1), g(2));
            let c1 = 0.5 * (y2 - y0);
            let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
            let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
            ((c3 * f + c2) * f + c1) * f + y1
        })
        .collect()
}

/// Same length out as in; pitch moved by `semis`.
fn pitch(b: Backend, x: &[f32], semis: f32) -> Vec<f32> {
    match b {
        Backend::Signalsmith | Backend::SignalsmithCheaper | Backend::SignalsmithShort => {
            let mut s = sig(b);
            s.set_transpose_factor_semitones(semis, None);
            let mut out = vec![0.0; x.len()];
            s.exact(x, &mut out);
            out
        }
        Backend::Timestretch => {
            use timestretch::{render, Parameters, PitchRatio, SessionConfig, TempoRate};
            render(
                x,
                SessionConfig {
                    source_sample_rate: SR,
                    output_sample_rate: SR,
                    channels: 1,
                    parameters: Parameters { tempo: TempoRate::new(1.0).unwrap(), pitch: PitchRatio::from_semitones(semis as f64).unwrap(), ..Parameters::default() },
                    ..SessionConfig::default()
                },
            )
            .unwrap()
            .samples
        }
        Backend::Wsola => {
            // Approach A of the plan: resample by the pitch ratio, then stretch back to the original length.
            let r = 2f32.powf(semis / 12.0);
            let shifted = resample(x, r);
            ws(&shifted, 1.0 / r)
        }
    }
}

// ---------------------------------------------------------------- report
struct Subject {
    name: &'static str,
    audio: Vec<f32>,
    /// (from, to) seconds of a steady pitch in the input, if any.
    pitched: Option<(f32, f32)>,
    expect_hz: f32,
    onsets_ms: Vec<f32>,
}

fn subjects() -> Vec<Subject> {
    vec![
        Subject { name: "kick", audio: lead(kick(), 0.05, 0.2), pitched: Some((0.05 + 0.10, 0.05 + 0.38)), expect_hz: 50.0, onsets_ms: vec![50.0] },
        Subject { name: "snare", audio: lead(snare(), 0.05, 0.2), pitched: None, expect_hz: 0.0, onsets_ms: vec![50.0] },
        Subject { name: "hat", audio: lead(hat(), 0.05, 0.2), pitched: None, expect_hz: 0.0, onsets_ms: vec![50.0] },
        Subject { name: "tone 440 Hz", audio: lead(tone(), 0.0, 0.0), pitched: Some((0.2, 0.8)), expect_hz: 440.0, onsets_ms: vec![] },
        Subject { name: "drum loop", audio: drum_loop(), pitched: None, expect_hz: 0.0, onsets_ms: { let mut v: Vec<f32> = (0..4).map(|b| 50.0 + b as f32 * 500.0).collect(); v.extend((0..8).map(|e| 50.0 + e as f32 * 250.0)); v } },
    ]
}

fn onset_stats(input: &[f32], out: &[f32], onsets_ms: &[f32], scale: f32) -> (String, String, String) {
    if onsets_ms.is_empty() {
        return ("-".into(), "-".into(), "-".into());
    }
    let (fi, fo) = (flux(input), flux(out));
    let (mut errs, mut widths, mut pre) = (Vec::new(), Vec::new(), f32::NEG_INFINITY);
    for t in onsets_ms {
        let ki = argmax(&fi, (*t as usize).saturating_sub(10), *t as usize + 10);
        let e = ki as f32 * scale;
        let ko = argmax(&fo, (e as usize).saturating_sub(40), e as usize + 40);
        errs.push(ko as f32 - e);
        widths.push(fwhm(&fo, ko) / fwhm(&fi, ki));
        let (a, b) = ((ko).saturating_sub(40), ko.saturating_sub(8));
        let before = fo[a..b.max(a + 1).min(fo.len())].iter().cloned().fold(0.0f32, f32::max);
        pre = pre.max(20.0 * (before.max(1e-9) / fo[ko].max(1e-9)).log10());
    }
    let mean_abs = errs.iter().map(|e| e.abs()).sum::<f32>() / errs.len() as f32;
    let max_abs = errs.iter().fold(0.0f32, |a, e| a.max(e.abs()));
    let width = widths.iter().sum::<f32>() / widths.len() as f32;
    (format!("{mean_abs:.1} / {max_abs:.1}"), format!("{width:.2}"), format!("{pre:.0}"))
}

fn write_wav(path: &std::path::Path, x: &[f32]) {
    let spec = hound::WavSpec { channels: 1, sample_rate: SR, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for v in x {
        w.write_sample((v.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn main() {
    let out_dir = std::env::args().nth(1).map(std::path::PathBuf::from);
    if let Some(d) = &out_dir {
        std::fs::create_dir_all(d).unwrap();
    }
    let backends = [Backend::Signalsmith, Backend::SignalsmithCheaper, Backend::SignalsmithShort, Backend::Timestretch, Backend::Wsola];
    let subs = subjects();
    if let Some(d) = &out_dir {
        write_wav(&d.join("loop-original.wav"), &subs[4].audio);
    }
    println!("Measurement baseline on the unprocessed input: kick tail peak {:.2} Hz (designed 50 Hz, so about {:+.1} cents of bias in every kick pitch figure), tone peak {:.2} Hz (440 Hz).\n", peak_hz(&subs[0].audio, 0.15, 0.43), cents(peak_hz(&subs[0].audio, 0.15, 0.43), 50.0), peak_hz(&subs[3].audio, 0.2, 0.8));
    println!("Synthetic material at 48 kHz mono: kick (sweep 170 to 50 Hz), snare, hat, 440 Hz tone, 2 s drum loop at 120 BPM. Onsets start 50 ms in.\n");
    println!("## Time stretch (pitch unchanged); tempo > 1 is faster and shorter\n");
    println!("| backend | sound | tempo | length error (ms) | onset timing error mean / max (ms) | attack width (flux peak FWHM), output / input | worst pre-echo (dB re onset peak) | pitch error (cents) | spectrum distance (dB) |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for b in backends {
        for s in &subs {
            for tempo in [0.5f32, 0.8, 1.25, 1.5, 2.0] {
                let out = stretch(b, &s.audio, tempo);
                let expect_len = s.audio.len() as f32 / tempo;
                let len_err = (out.len() as f32 - expect_len) / SRF * 1000.0;
                let (timing, rise, pre) = onset_stats(&s.audio, &out, &s.onsets_ms, 1.0 / tempo);
                let pitch_err = s.pitched.map(|(a, bb)| cents(peak_hz(&out, a / tempo, bb / tempo), s.expect_hz)).map_or("-".to_string(), |c| format!("{c:+.1}"));
                let spec = spectral_distance_db(&s.audio, &out);
                println!("| {} | {} | {tempo} | {len_err:+.1} | {timing} | {rise} | {pre} | {pitch_err} | {spec:.1} |", b.name(), s.name);
                if let (Some(d), "drum loop") = (&out_dir, s.name) {
                    if tempo == 0.8 || tempo == 1.25 {
                        write_wav(&d.join(format!("loop-stretch-{tempo}-{}.wav", b.slug())), &out);
                    }
                }
            }
        }
    }
    println!("\n## Pitch shift (length unchanged)\n");
    println!("| backend | sound | semitones | length error (ms) | onset timing error mean / max (ms) | attack width (flux peak FWHM), output / input | worst pre-echo (dB re onset peak) | pitch error (cents) |");
    println!("|---|---|---|---|---|---|---|---|");
    for b in backends {
        for s in &subs {
            for semis in [-12.0f32, -5.0, -2.0, 2.0, 5.0, 12.0] {
                let out = pitch(b, &s.audio, semis);
                let len_err = (out.len() as f32 - s.audio.len() as f32) / SRF * 1000.0;
                let (timing, rise, pre) = onset_stats(&s.audio, &out, &s.onsets_ms, 1.0);
                let ratio = 2f32.powf(semis / 12.0);
                let pitch_err = s.pitched.map(|(a, bb)| cents(peak_hz(&out, a, bb), s.expect_hz * ratio)).map_or("-".to_string(), |c| format!("{c:+.1}"));
                println!("| {} | {} | {semis:+} | {len_err:+.1} | {timing} | {rise} | {pre} | {pitch_err} |", b.name(), s.name);
                if let (Some(d), "drum loop") = (&out_dir, s.name) {
                    if semis == -5.0 || semis == 5.0 {
                        write_wav(&d.join(format!("loop-pitch{semis:+}-{}.wav", b.slug())), &out);
                    }
                }
            }
        }
    }
    println!("\n## Speed (release build, 2 s drum loop, mean of 20 runs; real-time factor = processing time / audio time)\n");
    println!("| backend | operation | time (ms) | real-time factor |");
    println!("|---|---|---|---|");
    let lp = &subs[4].audio;
    let dur = lp.len() as f32 / SRF;
    for b in backends {
        for (label, f) in [("stretch 1.25x", Box::new(|| stretch(b, lp, 1.25)) as Box<dyn Fn() -> Vec<f32>>), ("pitch +5", Box::new(|| pitch(b, lp, 5.0)))] {
            let _ = f();
            let t = Instant::now();
            for _ in 0..20 {
                std::hint::black_box(f());
            }
            let ms = t.elapsed().as_secs_f32() * 1000.0 / 20.0;
            println!("| {} | {label} | {ms:.2} | {:.4} |", b.name(), ms / 1000.0 / dur);
        }
    }
    let s = signalsmith_stretch::Stretch::preset_default(1, SR);
    println!("\nsignalsmith-stretch latency at 48 kHz (default preset): input {} frames, output {} frames", s.input_latency(), s.output_latency());
}

fn ws(x: &[f32], tempo: f32) -> Vec<f32> {
    wsola::stretch(x, std::num::NonZeroU32::new(SR).unwrap(), std::num::NonZeroU16::new(1).unwrap(), tempo).expect("wsola")
}


fn sig(b: Backend) -> signalsmith_stretch::Stretch {
    match b {
        Backend::SignalsmithCheaper => signalsmith_stretch::Stretch::preset_cheaper(1, SR),
        Backend::SignalsmithShort => signalsmith_stretch::Stretch::new(1, (0.02 * SRF) as usize, (0.005 * SRF) as usize),
        _ => signalsmith_stretch::Stretch::preset_default(1, SR),
    }
}
