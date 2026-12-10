//! Deterministic test sounds and a small project. The sounds use only additions and multiplications (no sine, no `powf`), so they are
//! the same bit for bit on every machine.

#![allow(dead_code)]

use drummachine_core::{ChainStep, Hit, KeyId, MemoryStore, Project, Trigger, content::ContentStore};
use weirdnet_media::waveform::{WavFormat, Waveform};

pub const RATE: u32 = 16_000;

fn wav(samples: Vec<f32>, rate: u32) -> Vec<u8> {
    Waveform::new(rate, 1, samples).unwrap().to_wav(WavFormat::Pcm16)
}

/// A falling triangle wave, 150 ms.
pub fn kick_wav() -> Vec<u8> {
    let (mut phase, mut step, mut amp) = (0.0f32, 0.02f32, 0.9f32);
    let samples = (0..2400)
        .map(|_| {
            let p = phase - phase.floor();
            let v = ((p * 2.0 - 1.0).abs() * 2.0 - 1.0) * amp;
            phase += step;
            step *= 0.9995;
            amp *= 0.9985;
            v
        })
        .collect();
    wav(samples, RATE)
}

/// Noise from a fixed generator, 100 ms.
pub fn snare_wav() -> Vec<u8> {
    let (mut state, mut amp) = (12_345u32, 0.7f32);
    let samples = (0..1600)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let v = ((state >> 8) as f32 / 8_388_608.0 - 1.0) * amp;
            amp *= 0.998;
            v
        })
        .collect();
    wav(samples, RATE)
}

/// Differenced noise, 50 ms.
pub fn hat_wav() -> Vec<u8> {
    let (mut state, mut amp, mut prev) = (777u32, 0.4f32, 0.0f32);
    let samples = (0..800)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (state >> 8) as f32 / 8_388_608.0 - 1.0;
            let v = (n - prev) * 0.5 * amp;
            prev = n;
            amp *= 0.996;
            v
        })
        .collect();
    wav(samples, RATE)
}

/// A constant square wave of amplitude 0.25, half a second: a sound a gate can cut.
pub fn pad_wav() -> Vec<u8> {
    wav((0..8000).map(|i| if (i / 32) % 2 == 0 { 0.25 } else { -0.25 }).collect(), RATE)
}

/// Four keys (kick, snare, hat, gated pad) at 240 BPM, a 4-beat loop (one second at 16 kHz), a four-on-the-floor kick, a backbeat snare,
/// eighth-note hats, and two passes on the timeline.
pub fn demo_project(store: &mut MemoryStore) -> Project {
    let mut p = Project::new("Golden");
    p.set_pad_count(4).unwrap();
    p.set_tempo(240.0).unwrap();
    let kick = p.add_instrument("kick", store.put(&kick_wav()).unwrap());
    let snare = p.add_instrument("snare", store.put(&snare_wav()).unwrap());
    let hat = p.add_instrument("hat", store.put(&hat_wav()).unwrap());
    let pad = p.add_instrument("pad", store.put(&pad_wav()).unwrap());
    for (i, inst) in [kick, snare, hat, pad].into_iter().enumerate() {
        p.keys[i].instrument = Some(inst);
    }
    p.keys[0].label = "Kick".into();
    p.keys[1].label = "Snare".into();
    p.keys[1].chain.push(ChainStep::new("weirdnet.gain").float("gain_db", 0.0).flag("invert", true));
    p.keys[2].label = "Hat".into();
    p.keys[3].label = "Pad".into();
    p.keys[3].trigger = Trigger::Gate;
    for step in [0, 4, 8, 12] {
        p.toggle_step(KeyId(0), step).unwrap();
    }
    for step in [4, 12] {
        p.toggle_step(KeyId(1), step).unwrap();
    }
    for step in (0..16).step_by(2) {
        p.toggle_step(KeyId(2), step).unwrap();
    }
    let first = p.loop_.hits.clone();
    p.append_pass(first, 4 * 960);
    let second = vec![
        Hit::new(KeyId(0), 0),
        Hit::new(KeyId(1), 960),
        Hit { key: KeyId(3), at: 1920, raw_at: Some(1900), length: Some(480) },
        Hit::new(KeyId(2), 2880),
    ];
    p.append_pass(second, 4 * 960);
    p
}

/// One sample of sound and silence after it: every hit is one frame that is not zero, so hits can be counted and placed exactly.
pub fn click_wav() -> Vec<u8> {
    let mut samples = vec![0.0; 16];
    samples[0] = 0.9;
    wav(samples, RATE)
}
