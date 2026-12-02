//! Follow-tempo: instruments that stretch to the tempo (pitch kept), the ratio rule, and the background stretch of the live side.

mod common;

use drummachine_core::model::{FollowTempo, StretchQuality};
use drummachine_core::render::{RenderSpec, Tail, Target, follow_ratio, key_sound, render};
use drummachine_core::{ContentStore, Hit, KeyId, Live, MemoryStore, Project};
use std::time::{Duration, Instant};
use weirdnet_audio_engine::{AudioSink, EngineOptions, ManualSink, SinkConfig};
use weirdnet_audio_plugin::Registry;
use weirdnet_media::waveform::{WavFormat, Waveform};

fn spec() -> RenderSpec {
    RenderSpec::new(common::RATE, 1)
}

fn tone_wav(hz: f64, frames: usize) -> Vec<u8> {
    Waveform::tone(common::RATE, hz, frames, 0.5).unwrap().to_wav(WavFormat::Float32)
}

fn follow(bpm: f64) -> Option<FollowTempo> {
    Some(FollowTempo { reference_bpm: bpm, quality: StretchQuality::Good })
}

fn project_with(wav: &[u8], follows: Option<FollowTempo>, bpm: f64) -> (Project, MemoryStore) {
    let mut store = MemoryStore::new();
    let mut p = Project::new("follow");
    p.set_pad_count(2).unwrap();
    p.set_tempo(bpm).unwrap();
    let id = p.add_instrument("loop", store.put(wav).unwrap());
    p.instruments[0].follow_tempo = follows;
    p.keys[0].instrument = Some(id);
    p.loop_.hits.push(Hit::new(KeyId(0), 0));
    (p, store)
}

fn hz(w: &Waveform) -> f64 {
    let x = w.samples();
    let mid = &x[x.len() / 4..x.len() * 3 / 4];
    mid.windows(2).filter(|p| p[0] <= 0.0 && p[1] > 0.0).count() as f64 * f64::from(w.sample_rate()) / mid.len() as f64
}

#[test]
fn a_follow_tempo_sound_is_stretched_by_reference_over_bpm_and_keeps_its_pitch() {
    let wav = tone_wav(440.0, 24_000);
    let reg = Registry::with_builtins();
    for (bpm, ratio) in [(120.0, 1.0), (60.0, 2.0), (240.0, 0.5), (96.0, 1.25)] {
        let (p, store) = project_with(&wav, follow(120.0), bpm);
        let w = key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap();
        assert_eq!(w.frames(), (24_000.0 * ratio) as usize, "{bpm} BPM");
        assert!((hz(&w) - 440.0).abs() < 8.0, "{bpm} BPM: {} Hz", hz(&w));
    }
}

#[test]
fn an_instrument_that_does_not_follow_keeps_its_length_at_any_tempo() {
    let wav = tone_wav(440.0, 24_000);
    for bpm in [60.0, 120.0, 240.0] {
        let (p, store) = project_with(&wav, None, bpm);
        let w = key_sound(&p, KeyId(0), &store, &Registry::with_builtins(), &spec()).unwrap().unwrap();
        assert_eq!(w.frames(), 24_000);
    }
}

#[test]
fn the_ratio_is_rounded_to_half_a_percent_and_limited() {
    let wav = tone_wav(440.0, 1_000);
    let ratio = |bpm: f64| {
        let (p, _) = project_with(&wav, follow(120.0), bpm);
        follow_ratio(&p, &p.instruments[0])
    };
    assert_eq!(ratio(120.0), None, "no stretch at the reference tempo");
    assert_eq!(ratio(118.9), ratio(118.8), "tempos a hair apart share one stretched sound");
    assert_eq!(ratio(118.9), Some(1.01));
    assert_eq!(ratio(400.0), Some(0.3), "0.3 is 120 / 400");
    assert_eq!(ratio(20.0), Some(4.0), "6 is limited to 4");
}

#[test]
fn the_export_stretches_the_sound_and_the_clock_scales_the_hits() {
    let wav = tone_wav(440.0, 24_000);
    let (p, store) = project_with(&wav, follow(120.0), 60.0);
    let out = render(&p, &store, &Registry::with_builtins(), &spec(), &Target::Loop { repeats: 1 }, Tail::Keep).unwrap();
    assert!(out.frames() >= 48_000, "the stretched sound is 48000 frames long, got {}", out.frames());
}

fn wait_for(live: &Live, what: &str) {
    let start = Instant::now();
    while !live.poll_stretch() {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}: the stretch did not finish");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn live_never_waits_for_a_stretch_and_ends_up_equal_to_the_export() {
    let wav = tone_wav(440.0, 24_000);
    let reg = Registry::with_builtins();
    let (mut p, store) = project_with(&wav, follow(120.0), 120.0);
    let config = SinkConfig::new(common::RATE, 1);
    let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
    live.set_project(&p, &store, &reg).unwrap();
    assert_eq!(live.stretch_pending(), 0, "at the reference tempo nothing is stretched");
    let mut sink = ManualSink::new();
    let _running = sink.start(config, audio.into_render()).unwrap();

    p.set_tempo(80.0).unwrap(); // ratio 1.5
    live.set_project(&p, &store, &reg).unwrap();
    assert_eq!(live.stretch_pending(), 1, "the stretch is queued, the call returned");
    // Until it is ready the previous sound plays (the loop already runs at the new tempo).
    wait_for(&live, "tempo 80");
    live.set_project(&p, &store, &reg).unwrap();
    assert_eq!(live.stretch_pending(), 0, "everything is cached now");
    assert!(!live.poll_stretch(), "ready is reported once");

    let (loop_frames, _) = live.loop_size();
    live.play();
    let mut got = Vec::new();
    while (got.len() as u64) < loop_frames {
        got.extend(sink.render_block(512.min(loop_frames as usize - got.len())).unwrap().to_vec());
    }
    let offline = render(&p, &store, &reg, &spec(), &Target::Loop { repeats: 1 }, Tail::Keep).unwrap();
    assert_eq!(got, offline.samples()[..got.len()], "live is the export, sample for sample");
}

#[test]
fn a_replaced_tempo_drops_its_stretch_and_a_return_to_a_known_ratio_is_instant() {
    let wav = tone_wav(440.0, 24_000);
    let reg = Registry::with_builtins();
    let (mut p, store) = project_with(&wav, follow(120.0), 80.0);
    let (mut live, _audio) = Live::new(SinkConfig::new(common::RATE, 1), EngineOptions::default()).unwrap();
    live.set_project(&p, &store, &reg).unwrap();
    wait_for(&live, "tempo 80");
    live.set_project(&p, &store, &reg).unwrap();
    let (cached, _) = live.bank().cached();
    for bpm in [90.0, 100.0, 110.0] {
        p.set_tempo(bpm).unwrap();
        live.set_project(&p, &store, &reg).unwrap(); // a drag: each one replaces the last
    }
    wait_for(&live, "tempo 110");
    p.set_tempo(80.0).unwrap();
    live.set_project(&p, &store, &reg).unwrap();
    assert_eq!(live.stretch_pending(), 0, "80 BPM was cached: no wait");
    assert!(live.bank().cached().0 >= cached, "the cache kept it");
}

#[test]
fn a_broken_chain_on_a_follow_tempo_key_is_an_error_at_once() {
    let wav = tone_wav(440.0, 2_000);
    let (mut p, store) = project_with(&wav, follow(120.0), 60.0);
    p.keys[0].chain.push(drummachine_core::ChainStep::new("weirdnet.nope"));
    let (mut live, _audio) = Live::new(SinkConfig::new(common::RATE, 1), EngineOptions::default()).unwrap();
    assert!(live.set_project(&p, &store, &Registry::with_builtins()).is_err());
}
