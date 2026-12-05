use super::*;
use crate::session::Field;
use drummachine_core::starter::starter_project;
use drummachine_core::{Live, MemoryStore};
use std::path::{Path, PathBuf};
use weirdnet_audio_engine::{AudioSink, EngineOptions, ManualSink, SinkConfig, SinkHandle};
use weirdnet_audio_plugin::Registry;
use weirdnet_media::waveform::{WavFormat, Waveform};

struct Rig {
    session: Session,
    _sink: ManualSink,
    _running: SinkHandle,
}

fn rig() -> Rig {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let config = SinkConfig::new(48_000, 2);
    let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
    live.set_project(&project, &store, &Registry::with_builtins()).unwrap();
    let mut sink = ManualSink::new();
    let running = sink.start(config, audio.into_render()).unwrap();
    Rig { session: Session::new(live, project, Box::new(store), false), _sink: sink, _running: running }
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("drummachine-tempo-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Noise bursts every `beat` seconds, `jitter` (0 to 1 of a beat) of random shift on each, for `beats` beats at 22.05 kHz.
fn beat_wav(bpm: f64, beats: usize, jitter: f64) -> Vec<u8> {
    let rate = 22_050u32;
    let beat = 60.0 / bpm;
    let mut samples = vec![0.0f32; (beat * beats as f64 * f64::from(rate)) as usize];
    let mut state = 4242u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from((state >> 8) as f32 / 8_388_608.0 - 1.0)
    };
    for k in 0..beats {
        let at = (k as f64 * beat + next().abs() * jitter * beat) * f64::from(rate);
        let mut amp = 0.8f32;
        for i in 0..(0.01 * f64::from(rate)) as usize {
            if let Some(s) = samples.get_mut(at as usize + i) {
                *s += next() as f32 * amp;
            }
            amp *= 0.995;
        }
    }
    Waveform::new(rate, 1, samples).unwrap().to_wav(WavFormat::Pcm16)
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

#[test]
fn a_wav_with_a_clear_beat_sets_the_tempo_and_one_undo_takes_it_back() {
    let dir = temp_dir("set");
    let mut r = rig();
    assert_eq!(r.session.bpm(), 100.0);
    let loop_wav = write(&dir, "Break 124.wav", &beat_wav(124.0, 40, 0.0));
    let pad = r.session.add_pad(Some(&loop_wav)).unwrap();
    assert_eq!(r.session.bpm(), 124.0);
    assert_eq!(r.session.message(), Some("Tempo set to 124 BPM from Break 124.wav"));
    let notice = r.session.tempo_notice().expect("a notice").clone();
    assert_eq!((notice.bpm, notice.previous, notice.file.as_str()), (124.0, 100.0, "Break 124.wav"));
    assert!(notice.confidence >= drummachine_core::tempo::CONFIDENT);
    assert!(r.session.tempo_notice_applied());
    assert_eq!(r.session.undo_label(), Some(WHAT));
    assert!(r.session.undo());
    assert_eq!(r.session.bpm(), 100.0);
    assert_eq!(r.session.pad_count(), pad + 1, "only the tempo is taken back; the pad stays");
    assert!(!r.session.tempo_notice_applied(), "the notice now offers it again");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn revert_goes_back_to_the_old_tempo_and_use_applies_it_again() {
    let dir = temp_dir("revert");
    let mut r = rig();
    r.session.add_pad(Some(&write(&dir, "a.wav", &beat_wav(140.0, 50, 0.0)))).unwrap();
    assert_eq!(r.session.bpm(), 140.0);
    r.session.revert_notice_tempo().unwrap();
    assert_eq!(r.session.bpm(), 100.0);
    assert_eq!(r.session.message(), Some("Tempo back to 100 BPM"));
    assert!(!r.session.tempo_notice_applied());
    assert_eq!(r.session.tempo_notice().map(|n| n.bpm), Some(140.0));
    r.session.use_notice_tempo(140.0).unwrap();
    assert_eq!(r.session.bpm(), 140.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_value_in_the_notice_can_be_typed_over() {
    let dir = temp_dir("typed");
    let mut r = rig();
    r.session.load_sound_file(0, &write(&dir, "b.wav", &beat_wav(110.0, 40, 0.0))).unwrap();
    assert_eq!(r.session.bpm(), 110.0, "a sound loaded onto a pad counts too");
    r.session.begin_typing(Field::NoticeTempo);
    assert_eq!(r.session.typed(Field::NoticeTempo), Some("110"));
    assert!(r.session.apply_typed(Field::NoticeTempo, "111.5"));
    assert_eq!(r.session.bpm(), 111.5);
    assert_eq!(r.session.tempo_notice().map(|n| n.bpm), Some(111.5));
    assert!(r.session.tempo_notice_applied());
    // revert still goes to the tempo from before the import
    r.session.revert_notice_tempo().unwrap();
    assert_eq!(r.session.bpm(), 100.0);
    assert!(!r.session.apply_typed(Field::NoticeTempo, "fast"));
    assert!(r.session.apply_typed(Field::NoticeTempo, "900"));
    assert_eq!(r.session.bpm(), 400.0, "held to the allowed range");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_beat_that_is_not_clear_is_offered_not_applied() {
    let dir = temp_dir("unsure");
    let mut r = rig();
    // hits that land up to a tenth of a beat late: the tempo shows, but not clearly
    let wav = beat_wav(120.0, 48, 0.1);
    let found = drummachine_core::tempo::detect(&Waveform::from_wav(&wav).unwrap()).expect("something");
    assert!(found.confidence < drummachine_core::tempo::CONFIDENT, "{found:?}");
    assert!(found.confidence >= drummachine_core::tempo::WORTH_OFFERING, "{found:?}");
    r.session.add_pad(Some(&write(&dir, "loose.wav", &wav))).unwrap();
    assert_eq!(r.session.bpm(), 100.0, "the tempo is left alone");
    let notice = r.session.tempo_notice().expect("a notice");
    assert!(!r.session.tempo_notice_applied());
    assert!(r.session.message().unwrap().contains("not sure"), "{:?}", r.session.message());
    let offered = notice.bpm;
    assert!(r.session.undo_label() == Some("adding the pad"));
    r.session.use_notice_tempo(offered).unwrap();
    assert_eq!(r.session.bpm(), offered);
    assert!(r.session.tempo_notice_applied());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_drum_hit_or_noise_says_nothing_and_leaves_the_tempo() {
    let dir = temp_dir("quiet");
    let mut r = rig();
    // a short sound is never analysed, a long one without a beat is ignored
    r.session.add_pad(Some(&write(&dir, "hit.wav", &beat_wav(60.0, 1, 0.0)))).unwrap();
    let mut state = 9u32;
    let noise: Vec<f32> = (0..22_050 * 20)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) as f32 / 8_388_608.0 - 1.0) * 0.3
        })
        .collect();
    let wav = Waveform::new(22_050, 1, noise).unwrap().to_wav(WavFormat::Pcm16);
    r.session.add_pad(Some(&write(&dir, "wash.wav", &wav))).unwrap();
    assert_eq!(r.session.bpm(), 100.0);
    assert!(r.session.tempo_notice().is_none());
    assert!(r.session.message().unwrap().starts_with("Added pad"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_notice_goes_with_the_project_and_can_be_dismissed() {
    let dir = temp_dir("gone");
    let mut r = rig();
    r.session.add_pad(Some(&write(&dir, "c.wav", &beat_wav(130.0, 40, 0.0)))).unwrap();
    assert!(r.session.tempo_notice().is_some());
    r.session.dismiss_tempo_notice();
    assert!(r.session.tempo_notice().is_none());
    assert_eq!(r.session.bpm(), 130.0, "dismissing keeps the tempo");
    r.session.add_pad(Some(&write(&dir, "d.wav", &beat_wav(95.0, 40, 0.0)))).unwrap();
    assert_eq!(r.session.tempo_notice().map(|n| n.previous), Some(130.0), "a new import replaces the notice");
    r.session.new_project().unwrap();
    assert!(r.session.tempo_notice().is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replacing_a_pad_sound_looks_for_the_new_tempo_and_bpm_asks_again() {
    let dir = temp_dir("pad-replace");
    let mut r = rig();
    r.session.load_sound_file(0, &write(&dir, "a.wav", &beat_wav(124.0, 40, 0.0))).unwrap();
    assert_eq!(r.session.bpm(), 124.0);
    r.session.dismiss_tempo_notice();
    r.session.load_sound_file(0, &write(&dir, "b.wav", &beat_wav(96.0, 32, 0.0))).unwrap();
    assert_eq!(r.session.bpm(), 96.0, "the replacing sound's tempo");
    r.session.dismiss_tempo_notice();
    r.session.revert_notice_tempo().unwrap();
    assert!(r.session.set_bpm(100.0).is_ok());
    r.session.detect_pad_tempo(0).unwrap();
    assert_eq!(r.session.tempo_notice().map(|n| n.bpm), Some(96.0), "BPM shows the notice again");
    assert_eq!(r.session.bpm(), 96.0);
    // a pad with no sound
    let empty = r.session.pad_count();
    r.session.add_pad(None).unwrap();
    assert!(r.session.detect_pad_tempo(empty).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}
