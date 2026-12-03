//! Editing a project: sounds, chains, parameters, passes, the per-column export, and the looping scenes a recording plays.

mod common;

use drummachine_core::content::ContentStore;
use drummachine_core::edit::*;
use drummachine_core::model::{Origin, Param};
use drummachine_core::render::{LoopSource, RenderSpec, Tail, Target, looping_scene, render};
use drummachine_core::{Hit, KeyId, MemoryStore, Project, Trigger};
use weirdnet_audio_plugin::Registry;
use weirdnet_media::waveform::{WavFormat, Waveform};

fn empty() -> (Project, MemoryStore) {
    let mut p = Project::new("e");
    p.set_pad_count(4).unwrap();
    p.set_tempo(240.0).unwrap();
    (p, MemoryStore::new())
}

#[test]
fn loading_a_sound_assigns_it_names_the_pad_and_keeps_the_origin() {
    let (mut p, mut store) = empty();
    let id = load_sound(&mut p, &mut store, KeyId(0), "Kick", &common::kick_wav(), Some(Origin::Disk("kick.wav".into()))).unwrap();
    assert_eq!(p.key(KeyId(0)).unwrap().instrument, Some(id));
    assert_eq!(p.key(KeyId(0)).unwrap().label, "Kick", "a numbered pad takes the sound's name");
    assert_eq!(p.instrument(id).unwrap().origin, Some(Origin::Disk("kick.wav".into())));
    set_label(&mut p, KeyId(1), "Mine").unwrap();
    load_sound(&mut p, &mut store, KeyId(1), "Snare", &common::snare_wav(), None).unwrap();
    assert_eq!(p.key(KeyId(1)).unwrap().label, "Mine", "a renamed pad keeps its name");
    p.validate().unwrap();
    assert!(store.contains(&p.instrument(id).unwrap().source));
}

#[test]
fn a_bad_sound_or_key_changes_nothing() {
    let (mut p, mut store) = empty();
    let before = p.clone();
    assert!(load_sound(&mut p, &mut store, KeyId(0), "x", b"not a wav", None).is_err());
    assert!(load_sound(&mut p, &mut store, KeyId(99), "x", &common::kick_wav(), None).is_err());
    assert_eq!(p, before);
    assert!(store.is_empty());
}

#[test]
fn clearing_a_sound_drops_an_unused_instrument_only() {
    let (mut p, mut store) = empty();
    let id = load_sound(&mut p, &mut store, KeyId(0), "Kick", &common::kick_wav(), None).unwrap();
    p.keys[1].instrument = Some(id);
    clear_sound(&mut p, KeyId(0)).unwrap();
    assert!(p.instrument(id).is_some(), "another key still uses it");
    clear_sound(&mut p, KeyId(1)).unwrap();
    assert!(p.instrument(id).is_none());
    p.validate().unwrap();
}

#[test]
fn names_are_checked_and_triggers_set() {
    let (mut p, _) = empty();
    assert!(set_label(&mut p, KeyId(0), "  ").is_err());
    assert!(set_label(&mut p, KeyId(0), &"x".repeat(33)).is_err());
    set_label(&mut p, KeyId(0), " Hat ").unwrap();
    assert_eq!(p.keys[0].label, "Hat");
    set_trigger(&mut p, KeyId(0), Trigger::Gate).unwrap();
    assert_eq!(p.keys[0].trigger, Trigger::Gate);
}

#[test]
fn a_chain_is_added_reordered_bypassed_and_removed() {
    let (mut p, _) = empty();
    let reg = Registry::with_builtins();
    let ids: Vec<&str> = reg.ids().collect();
    assert!(ids.len() >= 2);
    assert!(add_plugin(&mut p, &reg, KeyId(0), "nope").is_err());
    assert_eq!(add_plugin(&mut p, &reg, KeyId(0), ids[0]).unwrap(), 0);
    assert_eq!(add_plugin(&mut p, &reg, KeyId(0), ids[1]).unwrap(), 1);
    move_plugin(&mut p, KeyId(0), 0, 1).unwrap();
    assert_eq!(p.keys[0].chain[0].plugin, ids[1]);
    assert!(move_plugin(&mut p, KeyId(0), 0, 5).is_err());
    assert!(toggle_bypass(&mut p, KeyId(0), 0).unwrap());
    assert!(!toggle_bypass(&mut p, KeyId(0), 0).unwrap());
    remove_plugin(&mut p, KeyId(0), 0).unwrap();
    assert_eq!(p.keys[0].chain.len(), 1);
    assert!(remove_plugin(&mut p, KeyId(0), 3).is_err());
}

#[test]
fn parameters_are_read_set_and_nudged_within_their_range() {
    let (mut p, mut store) = empty();
    let reg = Registry::with_builtins();
    load_sound(&mut p, &mut store, KeyId(0), "Kick", &common::kick_wav(), None).unwrap();
    add_plugin(&mut p, &reg, KeyId(0), "weirdnet.gain").unwrap();
    let views = params_of(&p, &reg, KeyId(0), 0).unwrap();
    assert!(!views.is_empty());
    let db = views.iter().find(|v| v.name == "gain_db").expect("gain has gain_db");
    assert_eq!(db.value, Param::Float(0.0));
    set_param(&mut p, &reg, KeyId(0), 0, "gain_db", Param::Float(-6.0)).unwrap();
    assert_eq!(params_of(&p, &reg, KeyId(0), 0).unwrap().iter().find(|v| v.name == "gain_db").unwrap().value, Param::Float(-6.0));
    assert!(set_param(&mut p, &reg, KeyId(0), 0, "gain_db", Param::Float(1e9)).is_err());
    assert!(set_param(&mut p, &reg, KeyId(0), 0, "gain_db", Param::Bool(true)).is_err());
    assert!(set_param(&mut p, &reg, KeyId(0), 0, "nope", Param::Float(0.0)).is_err());
    let up = nudge_param(&mut p, &reg, KeyId(0), 0, "gain_db", 1).unwrap();
    let Param::Float(x) = up else { panic!() };
    assert!(x > -6.0 && x <= db.max);
    for _ in 0..100 {
        nudge_param(&mut p, &reg, KeyId(0), 0, "gain_db", 1).unwrap();
    }
    let Param::Float(top) = nudge_param(&mut p, &reg, KeyId(0), 0, "gain_db", 1).unwrap() else { panic!() };
    assert_eq!(top, db.max, "a nudge stops at the top of the range");
    p.validate().unwrap();
}

#[test]
fn the_column_export_is_the_processed_sound() {
    let (mut p, mut store) = empty();
    let reg = Registry::with_builtins();
    load_sound(&mut p, &mut store, KeyId(0), "Kick", &common::kick_wav(), None).unwrap();
    let spec = RenderSpec::new(common::RATE, 1);
    let plain = export_key(&p, &store, &reg, KeyId(0), &spec, WavFormat::Pcm16).unwrap();
    add_plugin(&mut p, &reg, KeyId(0), "weirdnet.gain").unwrap();
    set_param(&mut p, &reg, KeyId(0), 0, "gain_db", Param::Float(-6.0206)).unwrap();
    let quiet = export_key(&p, &store, &reg, KeyId(0), &spec, WavFormat::Pcm16).unwrap();
    let (a, b) = (Waveform::from_wav(&plain).unwrap(), Waveform::from_wav(&quiet).unwrap());
    assert_eq!(a.samples().len(), b.samples().len());
    let ratio = b.peak() / a.peak();
    assert!((ratio - 0.5).abs() < 0.01, "ratio {ratio}");
    assert!(export_key(&p, &store, &reg, KeyId(1), &spec, WavFormat::Pcm16).is_err(), "a pad with no sound has nothing to export");
}

#[test]
fn peaks_are_per_slice_maxima() {
    let w = Waveform::new(1000, 1, vec![0.0, 0.5, -0.25, 0.1, -1.0, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(peaks(&w, 4), vec![0.5, 0.25, 1.0, 0.0]);
    assert_eq!(peaks(&Waveform::new(1000, 1, vec![]).unwrap(), 3), vec![0.0; 3]);
    let (mut p, mut store) = empty();
    assert_eq!(key_peaks(&p, &store, KeyId(0), 8).unwrap(), None);
    load_sound(&mut p, &mut store, KeyId(0), "Kick", &common::kick_wav(), None).unwrap();
    let pk = key_peaks(&p, &store, KeyId(0), 8).unwrap().unwrap();
    assert_eq!(pk.len(), 8);
    assert!(pk[0] > 0.1 && pk[7] < pk[0]);
}

#[test]
fn passes_are_deleted_muted_committed_and_requantised() {
    let (mut p, _) = empty();
    let a = p.append_pass(vec![Hit { key: KeyId(0), at: 240, raw_at: Some(130), length: None }], 4);
    let b = p.append_pass(vec![Hit::new(KeyId(1), 0)], 4);
    let c = p.append_pass(vec![Hit::new(KeyId(2), 0)], 2);
    assert_eq!(p.timeline.passes.iter().map(|x| x.start).collect::<Vec<_>>(), vec![0, 3840, 7680]);
    assert_eq!(p.last_pass().unwrap().id, c);
    assert!(p.set_pass_muted(b, true) && p.pass(b).unwrap().muted);
    assert!(!p.set_pass_muted(PassId(99), true));
    // Deleting the middle pass closes the gap.
    assert!(p.delete_pass(b));
    assert_eq!(p.timeline.passes.iter().map(|x| (x.pass, x.start)).collect::<Vec<_>>(), vec![(a, 0), (c, 3840)]);
    assert!(!p.delete_pass(b));
    p.validate().unwrap();
    // Re-snapping from the raw tick, then committing.
    p.quantize.grid = drummachine_core::Grid::Eighth;
    assert_eq!(p.requantize_pass(a), Some(1));
    assert_eq!(p.pass(a).unwrap().hits[0].at, 0);
    assert!(p.commit_pass(a));
    assert_eq!(p.pass(a).unwrap().hits[0].raw_at, None);
    p.quantize.grid = drummachine_core::Grid::Quarter;
    assert_eq!(p.requantize_pass(a), Some(0), "a committed pass keeps its snap");
    assert_eq!(p.undo_last_pass(), Some(c));
    assert_eq!(p.undo_last_pass(), Some(a));
    assert_eq!(p.undo_last_pass(), None);
}

use drummachine_core::PassId;

#[test]
fn a_looping_scene_plays_a_pass_the_timeline_or_given_hits() {
    let mut store = MemoryStore::new();
    let mut p = common::demo_project(&mut store);
    let reg = Registry::with_builtins();
    let spec = RenderSpec::new(common::RATE, 1);
    let l = looping_scene(&p, &store, &reg, &spec, &LoopSource::Loop).unwrap();
    assert_eq!((l.loop_frames, l.loop_ticks), (16_000, 3_840));
    let pass = p.passes[0].id;
    let lp = looping_scene(&p, &store, &reg, &spec, &LoopSource::Pass(pass)).unwrap();
    assert_eq!(lp.loop_ticks, p.pass(pass).unwrap().ticks());
    let tl = looping_scene(&p, &store, &reg, &spec, &LoopSource::Timeline).unwrap();
    let offline = render(&p, &store, &reg, &spec, &Target::Timeline, Tail::Cut).unwrap();
    assert_eq!(tl.loop_frames as usize, offline.samples().len(), "the song loops over its own length");
    let hits = LoopSource::Hits { hits: vec![Hit::new(KeyId(0), 0)], loop_beats: 2 };
    let h = looping_scene(&p, &store, &reg, &spec, &hits).unwrap();
    assert_eq!((h.loop_frames, h.loop_ticks), (8_000, 1_920));
    for bad in [
        LoopSource::Hits { hits: vec![Hit::new(KeyId(0), 1_920)], loop_beats: 2 },
        LoopSource::Hits { hits: vec![Hit::new(KeyId(77), 0)], loop_beats: 2 },
        LoopSource::Hits { hits: vec![], loop_beats: 0 },
        LoopSource::Pass(PassId(99)),
    ] {
        assert!(looping_scene(&p, &store, &reg, &spec, &bad).is_err(), "{bad:?}");
    }
    p.timeline.passes.clear();
    p.passes.clear();
    assert!(looping_scene(&p, &store, &reg, &spec, &LoopSource::Timeline).is_err(), "an empty timeline cannot loop");
}

#[test]
fn tiling_repeats_a_pattern_into_a_longer_loop_and_cuts_it_for_a_shorter_one() {
    use drummachine_core::tile;
    let mut h = Hit::new(KeyId(1), 960);
    h.raw_at = Some(970);
    let hits = vec![Hit::new(KeyId(0), 0), h, Hit::new(KeyId(2), 3_839)];
    let long = tile(&hits, 3_840, 3_840 * 2 + 1_920);
    let at: Vec<u64> = long.iter().map(|h| h.at).collect();
    assert_eq!(at, vec![0, 960, 3_839, 3_840, 4_800, 7_679, 7_680, 8_640]);
    assert_eq!(long[4].raw_at, Some(4_810), "the press time moves with its copy");
    let short = tile(&hits, 3_840, 1_920);
    assert_eq!(short.len(), 2);
    assert!(tile(&hits, 0, 3_840).is_empty());
}

#[test]
fn the_loop_length_is_set_in_bars() {
    let mut store = MemoryStore::new();
    let mut p = drummachine_core::starter::starter_project(&mut store).unwrap();
    let n = p.loop_.hits.len();
    p.set_loop_bars(3).unwrap();
    assert_eq!((p.loop_.beats, p.loop_.bars(), p.loop_.hits.len()), (12, 3.0, 3 * n));
    assert!(p.set_loop_bars(0).is_err());
    assert!(p.set_loop_bars(drummachine_core::Loop::MAX_BARS + 1).is_err());
    p.validate().unwrap();
}

#[test]
fn growing_the_loop_copies_the_last_bar_not_the_first() {
    use drummachine_core::extend_last_bar;
    const BAR: u64 = 3_840;
    // Two bars: a kick on bar 1, a snare (with its press time) on bar 2.
    let mut snare = Hit::new(KeyId(1), BAR + 960);
    snare.raw_at = Some(BAR + 970);
    let hits = vec![Hit::new(KeyId(0), 0), snare];
    let four = extend_last_bar(&hits, 2 * BAR, 4 * BAR, BAR);
    let at: Vec<(u32, u64)> = four.iter().map(|h| (h.key.0, h.at)).collect();
    assert_eq!(at, vec![(0, 0), (1, BAR + 960), (1, 2 * BAR + 960), (1, 3 * BAR + 960)], "bars 3 and 4 are copies of bar 2");
    assert_eq!(four[2].raw_at, Some(2 * BAR + 970), "the press time moves with its copy");
    // Shorter: cut. A loop shorter than a bar repeats whole.
    assert_eq!(extend_last_bar(&hits, 2 * BAR, BAR, BAR).len(), 1);
    let half = extend_last_bar(&[Hit::new(KeyId(0), 0)], BAR / 2, BAR, BAR);
    assert_eq!(half.iter().map(|h| h.at).collect::<Vec<_>>(), vec![0, BAR / 2]);

    // Through the project: one bar to two, then the last bar (bar 2) copied when it grows again.
    let mut store = MemoryStore::new();
    let mut p = drummachine_core::starter::starter_project(&mut store).unwrap();
    p.set_loop_bars(2).unwrap();
    let k = p.keys[1].id;
    p.toggle_step(k, 16 + 3).unwrap(); // bar 2 only
    p.set_loop_bars(3).unwrap();
    assert!(p.step_is_on(k, 32 + 3), "bar 3 copies bar 2");
    assert!(!p.step_is_on(k, 3), "and bar 1 is as it was");
}

#[test]
fn a_bar_is_cloned_into_a_new_bar_right_after_it() {
    let mut store = MemoryStore::new();
    let mut p = drummachine_core::starter::starter_project(&mut store).unwrap();
    p.set_loop_bars(2).unwrap();
    let k = p.keys[1].id;
    p.toggle_step(k, 3).unwrap(); // bar 1 only
    p.toggle_step(k, 16 + 5).unwrap(); // bar 2 only
    p.clone_bar(0).unwrap();
    assert_eq!(p.loop_.beats, 12);
    assert!(p.step_is_on(k, 3) && p.step_is_on(k, 16 + 3), "bar 2 is now a copy of bar 1");
    assert!(!p.step_is_on(k, 16 + 5) && p.step_is_on(k, 32 + 5), "the old bar 2 moved to bar 3");
    p.validate().unwrap();
    assert!(p.clone_bar(3).is_err(), "there is no bar 4");
    p.set_loop_bars(drummachine_core::Loop::MAX_BARS).unwrap();
    assert!(p.clone_bar(0).is_err(), "16 bars at most");
}
