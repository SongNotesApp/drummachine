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
    let d = std::env::temp_dir().join(format!("drummachine-backing-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Noise bursts every beat at `bpm`, `beats` of them, at 22.05 kHz.
fn beat_wav(bpm: f64, beats: usize) -> Vec<u8> {
    let rate = 22_050u32;
    let beat = 60.0 / bpm;
    let mut samples = vec![0.0f32; (beat * beats as f64 * f64::from(rate)) as usize];
    let mut state = 4242u32;
    let mut next = move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from((state >> 8) as f32 / 8_388_608.0 - 1.0)
    };
    for k in 0..beats {
        let at = (k as f64 * beat * f64::from(rate)) as usize;
        let mut amp = 0.8f32;
        for i in 0..(0.01 * f64::from(rate)) as usize {
            if let Some(s) = samples.get_mut(at + i) {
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
fn loading_a_wav_makes_it_the_backing_track_shows_the_arrangement_and_finds_the_tempo() {
    let dir = temp_dir("load");
    let mut r = rig();
    assert!(r.session.backing().is_none());
    r.session.load_backing_file(&write(&dir, "Jam 128.wav", &beat_wav(128.0, 48))).unwrap();
    let b = r.session.backing().expect("a backing track");
    assert_eq!((b.name.as_str(), b.gain, b.muted, b.export, b.offset_ms), ("Jam 128", 1.0, false, false, 0.0));
    assert_eq!(r.session.view(), View::Arrangement, "Play plays it with the arrangement");
    assert_eq!(r.session.bpm(), 128.0);
    assert!(r.session.tempo_notice_applied());
    let info = r.session.backing_info().unwrap();
    assert!((info.secs - 48.0 * 60.0 / 128.0).abs() < 0.01);
    assert_eq!(info.peaks.len(), PEAK_BUCKETS);
    assert!(info.peaks.iter().any(|p| *p > 0.2));
    // 22.5 s at 128 BPM is 48 beats: 12 bars
    assert_eq!(r.session.backing_bars(), 12);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_tempo_and_the_track_undo_one_step_each() {
    let dir = temp_dir("undo");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(140.0, 50))).unwrap();
    assert_eq!(r.session.bpm(), 140.0);
    assert!(r.session.undo());
    assert_eq!(r.session.bpm(), 100.0);
    assert!(r.session.backing().is_some());
    assert!(r.session.undo());
    assert!(r.session.backing().is_none());
    assert_ne!(r.session.view(), View::Arrangement, "nothing left for the Arrangement view to play");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn volume_mute_start_and_export_are_each_changes_you_can_undo() {
    let dir = temp_dir("controls");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(120.0, 40))).unwrap();
    r.session.set_backing_gain(0.5).unwrap();
    r.session.set_backing_gain(0.25).unwrap();
    assert_eq!(r.session.backing().unwrap().gain, 0.25);
    r.session.nudge_backing_offset(10.0).unwrap();
    r.session.nudge_backing_offset(-25.0).unwrap();
    assert_eq!(r.session.backing().unwrap().offset_ms, -15.0);
    r.session.toggle_backing_mute().unwrap();
    assert!(r.session.backing().unwrap().muted);
    assert_eq!(r.session.backing_bars(), 0, "a muted track takes no room");
    r.session.set_backing_export(true).unwrap();
    assert!(r.session.backing().unwrap().export);
    assert!(r.session.undo());
    assert!(!r.session.backing().unwrap().export);
    assert!(r.session.undo());
    assert!(!r.session.backing().unwrap().muted);
    assert!(r.session.undo());
    assert_eq!(r.session.backing().unwrap().offset_ms, 0.0, "the quick nudges are one change");
    assert!(r.session.undo());
    assert_eq!(r.session.backing().unwrap().gain, 1.0, "so are the quick volume changes");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_volume_and_start_can_be_typed_and_are_limited() {
    let dir = temp_dir("typed");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(120.0, 40))).unwrap();
    r.session.begin_typing(Field::BackingVolume);
    assert_eq!(r.session.typed(Field::BackingVolume), Some("100"));
    assert!(r.session.apply_typed(Field::BackingVolume, "250"));
    assert_eq!(r.session.backing().unwrap().gain, 2.0);
    assert!(r.session.message().unwrap().contains("limited to 200%"));
    assert!(r.session.apply_typed(Field::BackingVolume, "80"));
    assert_eq!(r.session.backing().unwrap().gain, 0.8);
    assert!(r.session.apply_typed(Field::BackingStart, "-42.5"));
    assert_eq!(r.session.backing().unwrap().offset_ms, -42.5);
    assert_eq!(r.session.message(), Some("Backing track starts 42.5 ms early"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_export_leaves_the_track_out_until_chosen() {
    let dir = temp_dir("export");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(120.0, 16))).unwrap();
    let out = dir.join("mix.wav");
    r.session.export_mix(&out).unwrap();
    assert!(r.session.message().unwrap().ends_with("without the backing track"));
    let loop_len = Waveform::from_wav(&std::fs::read(&out).unwrap()).unwrap().duration_secs();
    r.session.set_backing_export(true).unwrap();
    r.session.export_mix(&out).unwrap();
    assert!(r.session.message().unwrap().ends_with("with the backing track"));
    let with = Waveform::from_wav(&std::fs::read(&out).unwrap()).unwrap().duration_secs();
    assert!(with > loop_len + 1.0 && (with - 8.0).abs() < 0.5, "{with} vs {loop_len}: the 8 s track sets the length");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_track_survives_save_and_open() {
    let dir = temp_dir("saved");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(120.0, 20))).unwrap();
    r.session.set_backing_offset_ms(30.0).unwrap();
    r.session.set_backing_export(true).unwrap();
    let file = dir.join("song");
    r.session.save_as(&file).unwrap();
    let mut other = rig();
    other.session.open(&file).unwrap();
    let b = other.session.backing().expect("the backing track came with the project");
    assert_eq!((b.name.as_str(), b.offset_ms, b.export), ("a", 30.0, true));
    assert!(other.session.backing_info().is_some(), "its audio came too");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn remove_takes_it_out_and_undo_brings_it_back() {
    let dir = temp_dir("remove");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "a.wav", &beat_wav(120.0, 20))).unwrap();
    r.session.remove_backing().unwrap();
    assert!(r.session.backing().is_none());
    assert!(r.session.remove_backing().is_err());
    assert!(r.session.undo());
    assert!(r.session.backing().is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_whole_project_made_in_the_session_comes_back_from_save_and_open() {
    let dir = temp_dir("whole");
    let mut r = rig();
    let s = &mut r.session;
    let a = s.save_loop("intro").unwrap();
    let b = s.save_loop("verse").unwrap();
    let c = s.save_loop("hook").unwrap();
    s.rename_saved(b, "verse two").unwrap();
    s.move_saved(c, 0).unwrap();
    s.arrange_saved(a).unwrap();
    s.arrange_saved(c).unwrap();
    let i = s.arrange_saved(b).unwrap();
    s.move_clip(i, 7).unwrap();
    s.delete_saved(a).unwrap();
    s.load_backing_file(&write(&dir, "Jam.wav", &beat_wav(120.0, 20))).unwrap();
    assert!(s.apply_typed(Field::Tempo, "123.45"), "typed after the track, whose tempo it found");
    s.set_backing_gain(0.7).unwrap();
    s.set_backing_offset_ms(-12.5).unwrap();
    s.set_backing_export(true).unwrap();
    let made = s.project().clone();
    assert!(!made.arrangement.is_empty() && made.bank.len() == 2);
    let folder = dir.join("song");
    s.save_as(&folder).unwrap();
    let mut other = rig();
    other.session.open(&folder).unwrap();
    assert_eq!(other.session.project(), &made);
    assert_eq!(other.session.bpm(), 123.45);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_project_file_goes_phone_to_desktop_and_back_with_its_backing_track_and_loop_range() {
    let dir = temp_dir("phone-desktop");
    // The phone: a backing track, a tempo, a bank, the arrangement and a loop range, saved through the picker as one file.
    let mut phone = rig();
    let s = &mut phone.session;
    let a = s.save_loop("intro").unwrap();
    s.arrange_saved(a).unwrap();
    s.load_backing_file(&write(&dir, "Jam.wav", &beat_wav(120.0, 20))).unwrap();
    assert!(s.apply_typed(Field::Tempo, "121.5"));
    s.set_backing_gain(0.6).unwrap();
    s.set_view(View::Arrangement).unwrap();
    s.set_loop_range(4, 12).unwrap();
    let made = s.project().clone();
    let file = dir.join("Beat.songnotes");
    std::fs::write(&file, s.bundle().unwrap()).unwrap();
    // The desktop opens it into a folder beside it, works on it, saves the folder and a copy for the phone.
    let mut desk = rig();
    let folder = drummachine_core::bundle::folder_beside(&file);
    desk.session.open_bundle(&std::fs::read(&file).unwrap(), &folder, "Beat.songnotes").unwrap();
    assert_eq!(desk.session.project(), &made);
    assert_eq!(desk.session.folder(), Some(dir.join("Beat").as_path()));
    assert!(desk.session.backing().is_some_and(|b| b.name == "Jam"));
    let beat = u64::from(drummachine_core::TICKS_PER_BEAT);
    let range = |s: &Session| {
        let r = s.project().arrangement_loop;
        Some((r.start / beat, r.end / beat, r.on))
    };
    assert_eq!(range(&desk.session), Some((4, 12, true)));
    desk.session.set_view(View::Arrangement).unwrap();
    desk.session.set_loop_range(8, 16).unwrap();
    desk.session.save().unwrap();
    let back = desk.session.save_bundle(&dir.join("Beat back")).unwrap();
    assert_eq!(back, dir.join("Beat back.songnotes"));
    let edited = desk.session.project().clone();
    // The phone opens the desktop's copy over its own project.
    let mut phone2 = rig();
    phone2.session.open_bundle(&std::fs::read(&back).unwrap(), &dir.join("phone").join("project"), "Beat back.songnotes").unwrap();
    assert_eq!(phone2.session.project(), &edited);
    assert_eq!(phone2.session.bpm(), 121.5);
    assert!(phone2.session.backing().is_some_and(|b| b.name == "Jam" && (b.gain - 0.6).abs() < 1e-6));
    assert_eq!(range(&phone2.session), Some((8, 16, true)), "the desktop's loop range came back");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn replacing_the_track_looks_for_the_new_tempo() {
    let dir = temp_dir("replace");
    let mut r = rig();
    r.session.load_backing_file(&write(&dir, "First 128.wav", &beat_wav(128.0, 48))).unwrap();
    assert_eq!(r.session.bpm(), 128.0);
    r.session.dismiss_tempo_notice();
    r.session.load_backing_file(&write(&dir, "Second 140.wav", &beat_wav(140.0, 56))).unwrap();
    assert_eq!(r.session.bpm(), 140.0, "the new track's tempo");
    assert_eq!(r.session.tempo_notice().map(|n| n.file.as_str()), Some("Second 140.wav"));
    assert_eq!(r.session.backing().unwrap().name, "Second 140");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn detect_bpm_shows_the_notice_again_after_it_was_closed() {
    let dir = temp_dir("detect");
    let mut r = rig();
    assert!(r.session.detect_backing_tempo().is_err(), "no track yet");
    r.session.load_backing_file(&write(&dir, "Jam 128.wav", &beat_wav(128.0, 48))).unwrap();
    r.session.dismiss_tempo_notice();
    assert!(r.session.set_bpm(100.0).is_ok());
    r.session.detect_backing_tempo().unwrap();
    let n = r.session.tempo_notice().expect("the notice is back").clone();
    assert_eq!((n.file.as_str(), n.bpm, n.previous), ("Jam 128.wav", 128.0, 100.0));
    assert_eq!(r.session.bpm(), 128.0, "a clear beat is applied, as on import");
    assert_eq!(r.session.last_found_tempo(), Some(("Jam 128.wav", 128.0)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_track_with_no_beat_says_so_instead_of_nothing() {
    let dir = temp_dir("nobeat");
    let mut r = rig();
    let short = Waveform::new(22_050, 1, vec![0.1f32; 11_025]).unwrap().to_wav(WavFormat::Pcm16);
    r.session.load_backing_file(&write(&dir, "Blip.wav", &short)).unwrap();
    assert!(r.session.message().unwrap().contains("too short to find a tempo"), "{:?}", r.session.message());
    let silence = Waveform::new(22_050, 1, vec![0.0f32; 22_050 * 6]).unwrap().to_wav(WavFormat::Pcm16);
    r.session.load_backing_file(&write(&dir, "Hush.wav", &silence)).unwrap();
    assert!(r.session.message().unwrap().contains("No beat found in Hush.wav"), "{:?}", r.session.message());
    assert_eq!(r.session.bpm(), 100.0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_loop_view_plays_the_track_from_the_arrangement_playhead() {
    let dir = temp_dir("under-loop");
    let mut r = rig();
    // 22.5 s at 128 BPM: 12 bars
    r.session.load_backing_file(&write(&dir, "Jam 128.wav", &beat_wav(128.0, 48))).unwrap();
    assert_eq!(r.session.view(), View::Arrangement);
    r.session.seek_beats(16.0); // bar 5
    r.session.set_view(View::Loop).unwrap();
    assert_eq!(r.session.loop_backing_from_beats(), 16.0);
    let loop_beats = f64::from(r.session.project().loop_.beats());
    let u = r.session.under_loop().expect("on by default");
    assert!(!u.repeat, "runs on by default");
    let rate = f64::from(r.session.live.timing().sample_rate);
    assert!((u.from_frame as f64 - 16.0 * 60.0 / 128.0 * rate).abs() < 2.0);
    // the rest of the track is 8 bars: the scene holds that many trips of a one-bar loop
    assert_eq!(r.session.play_beats(), 32.0_f64.max(loop_beats));
    r.session.toggle_loop_backing_repeat().unwrap();
    assert_eq!(r.session.play_beats(), loop_beats, "repeat keeps the loop's length");
    r.session.toggle_loop_backing_repeat().unwrap();
    r.session.toggle_arm();
    assert_eq!(r.session.play_beats(), loop_beats, "armed, a pass stays one loop long");
    r.session.toggle_arm();
    assert_eq!(r.session.play_beats(), 32.0);
    r.session.toggle_loop_backing().unwrap();
    assert!(r.session.under_loop().is_none());
    assert_eq!(r.session.play_beats(), loop_beats);
    r.session.toggle_loop_backing().unwrap();
    r.session.toggle_backing_mute().unwrap();
    assert!(r.session.under_loop().is_none(), "muted, it stays out");
    std::fs::remove_dir_all(&dir).unwrap();
}
