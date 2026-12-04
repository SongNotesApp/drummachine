//! The project a new session starts with: eight synthesized sounds and a simple beat, so the pads sound before anything is loaded.
//!
//! The sounds are generated, not recorded: each is a few hundred samples of arithmetic, stored as 16-bit WAV in the content store like any
//! loaded sound. They are a starting point, not a kit worth keeping.

use crate::content::ContentStore;
use crate::error::CoreError;
use crate::model::{KeyId, Project, Trigger};
use std::f32::consts::TAU;
use weirdnet_media::waveform::{WavFormat, Waveform};

const RATE: u32 = 48_000;

/// Every sound is scaled so the 16-step loop, where kick, hat and snare overlap, peaks under full scale.
const HEADROOM: f32 = 0.45;

fn wav(samples: Vec<f32>) -> Vec<u8> {
    Waveform::new(RATE, 1, samples).expect("a mono waveform").to_wav(WavFormat::Pcm16)
}

/// A decaying sine that falls in pitch: a kick or a tom.
fn thump(start_hz: f32, end_hz: f32, seconds: f32, amp: f32) -> Vec<f32> {
    let n = (RATE as f32 * seconds) as usize;
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            phase += (start_hz + (end_hz - start_hz) * t.sqrt()) / RATE as f32;
            (phase * TAU).sin() * amp * (1.0 - t).powi(2)
        })
        .collect()
}

/// Noise from a fixed generator with a decay, optionally high-passed by differencing.
fn noise(seed: u32, seconds: f32, amp: f32, decay: f32, bright: bool) -> Vec<f32> {
    let n = (RATE as f32 * seconds) as usize;
    let (mut state, mut prev) = (seed, 0.0f32);
    (0..n)
        .map(|i| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = (state >> 8) as f32 / 8_388_608.0 - 1.0;
            let v = if bright { (x - prev) * 0.5 } else { x };
            prev = x;
            v * amp * (-(i as f32) * decay / n as f32).exp()
        })
        .collect()
}

fn mix(a: Vec<f32>, b: Vec<f32>) -> Vec<f32> {
    let n = a.len().max(b.len());
    (0..n).map(|i| a.get(i).copied().unwrap_or(0.0) + b.get(i).copied().unwrap_or(0.0)).collect()
}

/// A ring of two close pitches with a short decay: a cowbell or a rim.
fn ring(a: f32, b: f32, seconds: f32, amp: f32, decay: f32) -> Vec<f32> {
    let n = (RATE as f32 * seconds) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let v = (t * a * TAU).sin().signum() * 0.5 + (t * b * TAU).sin().signum() * 0.5;
            v * amp * (-(i as f32) * decay / n as f32).exp()
        })
        .collect()
}

/// Eight pads, 16 steps in four beats at 100 BPM, with a four-on-the-floor kick, a backbeat snare and eighth-note hats.
pub fn starter_project(store: &mut dyn ContentStore) -> Result<Project, CoreError> {
    let mut p = Project::new("Starter");
    p.set_pad_count(8)?;
    p.set_tempo(100.0)?;
    let sounds = stock_sounds();
    for (i, (name, samples)) in sounds.into_iter().enumerate() {
        let id = p.add_instrument(name, store.put(&wav(samples.into_iter().map(|s| s * HEADROOM).collect()))?);
        p.keys[i].label = name.to_string();
        p.keys[i].instrument = Some(id);
    }
    p.keys[3].trigger = Trigger::Gate;
    for step in [0, 4, 8, 12] {
        p.toggle_step(KeyId(0), step)?;
    }
    for step in [4, 12] {
        p.toggle_step(KeyId(1), step)?;
    }
    for step in (0..16).step_by(2) {
        p.toggle_step(KeyId(2), step)?;
    }
    p.validate()?;
    Ok(p)
}

/// The eight starter-kit sounds, in the same order as a new project, that can be added to an empty (or any) kit.
pub fn stock_names() -> &'static [&'static str] {
    &["Kick", "Snare", "Hat", "Open hat", "Clap", "Tom", "Rim", "Cowbell"]
}

fn stock_sounds() -> [(&'static str, Vec<f32>); 8] {
    [
        ("Kick", thump(150.0, 45.0, 0.35, 0.95)),
        ("Snare", mix(thump(220.0, 160.0, 0.12, 0.45), noise(1, 0.18, 0.55, 6.0, false))),
        ("Hat", noise(2, 0.06, 0.5, 5.0, true)),
        ("Open hat", noise(3, 0.30, 0.45, 4.0, true)),
        ("Clap", mix(noise(4, 0.15, 0.6, 7.0, false), noise(5, 0.03, 0.5, 1.0, false))),
        ("Tom", thump(220.0, 110.0, 0.30, 0.8)),
        ("Rim", ring(1800.0, 2400.0, 0.04, 0.5, 5.0)),
        ("Cowbell", ring(540.0, 810.0, 0.25, 0.4, 5.0)),
    ]
}

/// The 16-bit WAV bytes of a starter-kit sound, named as in [`stock_names`].
pub fn stock_wav(name: &str) -> Option<Vec<u8>> {
    let want = name.trim();
    stock_sounds()
        .into_iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(want))
        .map(|(_, samples)| wav(samples.into_iter().map(|s| s * HEADROOM).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MemoryStore;
    use crate::render::{RenderSpec, Tail, Target, render};
    use weirdnet_audio_plugin::Registry;

    #[test]
    fn the_starter_project_is_valid_and_renders_a_loop_that_is_not_silent_or_clipping() {
        let mut store = MemoryStore::new();
        let p = starter_project(&mut store).unwrap();
        assert_eq!((p.keys.len(), p.loop_.hits.len()), (8, 4 + 2 + 8));
        let w = render(&p, &store, &Registry::with_builtins(), &RenderSpec::new(48_000, 2), &Target::Loop { repeats: 1 }, Tail::Wrap).unwrap();
        assert_eq!(w.frames(), 4 * 28_800, "four beats at 100 BPM and 48 kHz");
        assert!(w.peak() > 0.3 && w.peak() < 1.0, "peak {}", w.peak());
        assert!(w.samples().iter().all(|s| s.is_finite()));
    }
}
