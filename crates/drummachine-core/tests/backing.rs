//! The backing track: it plays in the arrangement and the song at its own speed, shifts by its offset, follows a locate, and is in the
//! export only when asked for.

use drummachine_core::backing::{Backing, CHUNK_MS, Prepared};
use drummachine_core::content::{ContentStore, MemoryStore};
use drummachine_core::render::{LoopSource, RenderSpec, Tail, Target, looping_scene_backed, render};
use drummachine_core::{Project, file};
use std::sync::Arc;
use weirdnet_audio_engine::{SceneRenderer, render_offline};
use weirdnet_audio_plugin::Registry;
use weirdnet_media::waveform::{WavFormat, Waveform};

const SPEC: RenderSpec = RenderSpec::new(48_000, 2);

/// A mono ramp that restarts every 997 frames, so a frame's value says which frame of the track it is.
fn track(frames: usize) -> Waveform {
    Waveform::new(48_000, 1, (0..frames).map(|i| 0.1 + 0.8 * (i % 997) as f32 / 997.0).collect::<Vec<f32>>()).unwrap()
}

fn project_with(backing: impl FnOnce(&mut Backing), frames: usize) -> (Project, MemoryStore) {
    let mut store = MemoryStore::new();
    let source = store.put(&track(frames).to_wav(WavFormat::Float32)).unwrap();
    let mut p = Project::new("with a backing track");
    p.set_tempo(120.0).unwrap();
    let mut b = Backing::new("Backing", source);
    backing(&mut b);
    p.backing = Some(b);
    (p, store)
}

fn scene_of(p: &Project, store: &MemoryStore, source: &LoopSource) -> Result<drummachine_core::render::LoopingScene, drummachine_core::CoreError> {
    let prepared = Prepared::load(p.backing.as_ref().unwrap(), store, &SPEC).unwrap();
    looping_scene_backed(p, &SPEC, source, &mut |_| Ok(None), Some(&prepared))
}

fn left(w: &Waveform) -> Vec<f32> {
    w.samples().chunks(2).map(|f| f[0]).collect()
}

fn expected(i: i64) -> f32 {
    if i < 0 { 0.0 } else { 0.1 + 0.8 * (i % 997) as f32 / 997.0 }
}

#[test]
fn the_arrangement_plays_the_track_from_its_start_even_when_it_has_no_clips() {
    // 5 s at 120 BPM: 2.5 bars, so the song is 3 bars (6 s)
    let (p, store) = project_with(|_| {}, 240_000);
    let looped = scene_of(&p, &store, &LoopSource::Arrangement).unwrap();
    assert_eq!(looped.loop_frames, 288_000, "rounded up to the whole bar");
    let heard = left(&render_offline(&Arc::new(looped.scene), 288_000));
    for i in [0usize, 1, 996, 997, 2400, 100_000, 239_999] {
        assert_eq!(heard[i], expected(i as i64), "frame {i}");
    }
    assert!(heard[240_000..].iter().all(|s| *s == 0.0), "silent after the track");
    assert!(heard[..240_000].iter().zip(0..).all(|(h, i)| *h == expected(i)), "every frame of the track, none doubled or dropped");
}

#[test]
fn the_start_moves_with_the_offset_both_ways() {
    for ms in [100.0, -100.0, 25.5] {
        let (p, store) = project_with(|b| b.offset_ms = ms, 240_000);
        let looped = scene_of(&p, &store, &LoopSource::Timeline).unwrap();
        let heard = left(&render_offline(&Arc::new(looped.scene), 200_000));
        let shift = (ms * 48.0).round() as i64;
        for i in [0usize, 4_799, 4_800, 4_801, 50_000, 199_999] {
            assert_eq!(heard[i], expected(i as i64 - shift), "{ms} ms, frame {i}");
        }
    }
}

#[test]
fn volume_and_mute() {
    let (p, store) = project_with(|b| b.gain = 0.5, 48_000);
    let heard = left(&render_offline(&Arc::new(scene_of(&p, &store, &LoopSource::Arrangement).unwrap().scene), 48_000));
    assert!((heard[500] - expected(500) * 0.5).abs() < 1e-6);
    // muted: nothing plays, the loop is not stretched to it, and an empty arrangement is an empty arrangement again
    let (p, store) = project_with(|b| b.muted = true, 48_000);
    assert!(scene_of(&p, &store, &LoopSource::Arrangement).is_err());
}

#[test]
fn only_the_arrangement_and_the_song_play_it() {
    let (p, store) = project_with(|_| {}, 48_000);
    let looped = scene_of(&p, &store, &LoopSource::Loop).unwrap();
    assert!(looped.scene.events().is_empty());
    assert_eq!(looped.loop_frames, 96_000, "the one-bar step loop at 120 BPM, as before");
}

#[test]
fn a_locate_lands_on_the_matching_part_within_one_piece() {
    let (p, store) = project_with(|_| {}, 240_000);
    let scene = Arc::new(scene_of(&p, &store, &LoopSource::Arrangement).unwrap().scene);
    let mut r = SceneRenderer::new(scene);
    r.locate(100_123);
    let mut out = vec![0.0f32; 2 * 9_600];
    r.render(&mut out);
    let heard = left(&Waveform::new(48_000, 2, out).unwrap());
    let piece = 48_000 * CHUNK_MS as i64 / 1000; // 2 400 frames
    let next_piece = (100_123 / piece + 1) * piece;
    let silent = (next_piece - 100_123) as usize;
    assert!(silent as i64 <= piece);
    assert!(heard[..silent].iter().all(|s| *s == 0.0));
    for i in [silent, silent + 1, 5_000, 9_000] {
        assert_eq!(heard[i], expected(100_123 + i as i64), "{i} frames after the locate");
    }
}

#[test]
fn export_has_the_track_only_when_asked() {
    let (mut p, store) = project_with(|_| {}, 96_000);
    p.arrangement.clips.clear();
    let reg = Registry::with_builtins();
    let without = render(&p, &store, &reg, &SPEC, &Target::Arrangement, Tail::Keep).unwrap();
    assert_eq!(without.frames(), 0, "the default leaves the track out");
    p.backing.as_mut().unwrap().export = true;
    p.backing.as_mut().unwrap().offset_ms = 50.0;
    let with = render(&p, &store, &reg, &SPEC, &Target::Arrangement, Tail::Keep).unwrap();
    assert_eq!(with.frames(), 96_000 + 2_400);
    let heard = left(&with);
    assert_eq!(heard[2_400 + 700], expected(700));
    assert_eq!(heard[100], 0.0);
    p.backing.as_mut().unwrap().muted = true;
    assert_eq!(render(&p, &store, &reg, &SPEC, &Target::Arrangement, Tail::Keep).unwrap().frames(), 0, "muted stays out");
}

#[test]
fn the_track_is_saved_with_the_project() {
    let (mut p, store) = project_with(
        |b| {
            b.offset_ms = -12.5;
            b.gain = 0.8;
            b.export = true;
        },
        48_000,
    );
    let json = file::to_json(&p).unwrap();
    assert_eq!(file::from_json(&json).unwrap(), p);
    assert!(file::referenced_content(&p).contains(&p.backing.as_ref().unwrap().source));
    let dir = std::env::temp_dir().join(format!("dm-backing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    file::save(&dir, &p, &store).unwrap();
    let (loaded, audio) = file::load(&dir).unwrap();
    assert_eq!(loaded, p);
    assert!(audio.get(&loaded.backing.as_ref().unwrap().source).is_ok(), "its audio is in the folder");
    std::fs::remove_dir_all(&dir).unwrap();
    // a project without one writes nothing about it, like a file from before
    p.backing = None;
    assert!(!file::to_json(&p).unwrap().contains("\"backing\""));
}

#[test]
fn a_bad_volume_or_start_is_refused() {
    let bad: [fn(&mut Backing); 5] =
        [|b| b.gain = 2.5, |b| b.gain = -0.1, |b| b.gain = f32::NAN, |b| b.offset_ms = 70_000.0, |b| b.offset_ms = f64::NAN];
    for change in bad {
        let (p, _) = project_with(change, 100);
        assert!(p.validate().is_err());
    }
}
