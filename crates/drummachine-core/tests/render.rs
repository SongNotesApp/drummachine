//! Rendering rules: exact frames, tempo, repeats, tails, gates, muting, chains, formats, errors.

mod common;

use drummachine_core::render::{RenderSpec, Tail, Target, key_sound, render};
use drummachine_core::{ChainStep, ContentStore, CoreError, Hit, KeyId, MemoryStore, Project, Tempo, Trigger};
use weirdnet_audio_plugin::Registry;
use weirdnet_media::pcm::decode_wav;
use weirdnet_media::waveform::{WavFormat, Waveform};

fn spec() -> RenderSpec {
    RenderSpec::new(common::RATE, 1)
}

fn run(p: &Project, store: &MemoryStore, target: Target, tail: Tail) -> Waveform {
    render(p, store, &Registry::with_builtins(), &spec(), &target, tail).unwrap()
}

fn first_sound_frame(w: &Waveform) -> usize {
    w.samples().iter().position(|s| *s != 0.0).expect("not silent")
}

fn single_hit(bpm: f64, at: u64) -> (Project, MemoryStore) {
    let mut store = MemoryStore::new();
    let mut p = Project::new("one");
    p.set_pad_count(2).unwrap();
    p.set_tempo(bpm).unwrap();
    let kick = p.add_instrument("kick", store.put(&common::kick_wav()).unwrap());
    p.keys[0].instrument = Some(kick);
    p.loop_.hits.push(Hit::new(KeyId(0), at));
    (p, store)
}

#[test]
fn a_hit_starts_on_the_exact_frame_of_its_tick() {
    for (bpm, at) in [(120.0, 960), (133.0, 1200), (97.3, 240), (240.0, 3000)] {
        let (p, store) = single_hit(bpm, at);
        let w = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
        assert_eq!(first_sound_frame(&w) as u64, Tempo::new(bpm).unwrap().tick_to_frame(at, common::RATE), "{bpm} BPM, tick {at}");
    }
}

#[test]
fn tempo_scales_the_clock_and_keeps_the_sound() {
    let (mut p, store) = single_hit(120.0, 960);
    let slow = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
    p.set_tempo(240.0).unwrap();
    let fast = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
    assert_eq!(slow.frames(), 2 * fast.frames());
    assert_eq!(first_sound_frame(&slow), 2 * first_sound_frame(&fast));
    // the sound is not stretched: the same samples follow the start.
    let (a, b) = (first_sound_frame(&slow), first_sound_frame(&fast));
    assert_eq!(&slow.samples()[a..a + 2400], &fast.samples()[b..b + 2400]);
}

#[test]
fn repeats_lengthen_the_render_and_a_wrapped_tail_makes_it_periodic() {
    let mut store = MemoryStore::new();
    let p = common::demo_project(&mut store);
    let one = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Wrap);
    let two = run(&p, &store, Target::Loop { repeats: 2 }, Tail::Wrap);
    assert_eq!((one.frames(), two.frames()), (16_000, 32_000));
    assert_eq!(&two.samples()[..16_000], one.samples());
    assert_eq!(&two.samples()[16_000..], one.samples());
}

#[test]
fn cut_keep_and_wrap_treat_the_tail_differently() {
    let (p, store) = single_hit(240.0, 3840 - 480); // a kick a half beat before the loop end: it rings past it
    let cut = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
    let keep = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Keep);
    let wrap = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Wrap);
    let at = 14_000;
    assert_eq!((cut.frames(), keep.frames(), wrap.frames()), (16_000, at + 2400, 16_000));
    assert_eq!(cut.samples(), &keep.samples()[..16_000], "cut is the start of keep");
    assert_eq!(keep.samples()[16_000..16_000 + 400], wrap.samples()[..400], "the tail lands on the start");
    assert_eq!(wrap.samples()[400], 0.0, "past the tail the start is silent again");
}

#[test]
fn a_gate_key_stops_with_its_held_length_and_a_one_shot_ignores_it() {
    let mut store = MemoryStore::new();
    let mut p = Project::new("gate");
    p.set_pad_count(1).unwrap();
    p.set_tempo(240.0).unwrap();
    let pad = p.add_instrument("pad", store.put(&common::pad_wav()).unwrap());
    p.keys[0].instrument = Some(pad);
    p.loop_.hits.push(Hit { key: KeyId(0), at: 0, raw_at: None, length: Some(960) }); // one beat = 4000 frames
    let oneshot = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Keep);
    assert_eq!(oneshot.frames(), 16_000);
    assert!(oneshot.samples()[..8000].iter().all(|s| s.abs() > 0.2), "plays all 8000 frames");
    p.keys[0].trigger = Trigger::Gate;
    let gate = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Keep);
    assert!(gate.samples()[..3999].iter().all(|s| s.abs() > 0.2));
    assert!(gate.samples()[4000..].iter().all(|s| *s == 0.0 || s.abs() <= 0.25));
    assert!(gate.samples()[4080..].iter().all(|s| *s == 0.0), "the 5 ms release is 80 frames");
    assert!(gate.samples()[4040].abs() < gate.samples()[3999].abs() && gate.samples()[4040] != 0.0, "it fades, not cuts");
}

#[test]
fn a_gate_with_no_recorded_length_plays_to_the_end() {
    let mut store = MemoryStore::new();
    let mut p = Project::new("gate");
    p.set_pad_count(1).unwrap();
    let pad = p.add_instrument("pad", store.put(&common::pad_wav()).unwrap());
    p.keys[0].instrument = Some(pad);
    p.keys[0].trigger = Trigger::Gate;
    p.loop_.hits.push(Hit::new(KeyId(0), 0));
    let w = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Keep);
    assert!(w.samples()[..8000].iter().all(|s| s.abs() > 0.2));
}

#[test]
fn passes_sit_on_the_timeline_and_a_muted_pass_is_silent_but_keeps_its_time() {
    let mut store = MemoryStore::new();
    let mut p = common::demo_project(&mut store);
    let tl = run(&p, &store, Target::Timeline, Tail::Keep);
    assert_eq!(tl.frames(), 32_000);
    let pass0 = run(&p, &store, Target::Pass(p.passes[0].id), Tail::Keep);
    assert_eq!(&tl.samples()[..16_000], &pass0.samples()[..16_000]);
    p.passes[0].muted = true;
    let muted = run(&p, &store, Target::Timeline, Tail::Keep);
    assert_eq!(muted.frames(), 32_000);
    assert!(muted.samples()[..16_000].iter().all(|s| *s == 0.0));
    assert_eq!(&muted.samples()[16_000..], &tl.samples()[16_000..]);
}

#[test]
fn a_chain_changes_the_sound_and_the_instrument_chain_runs_before_the_key_chain() {
    let (mut p, store) = single_hit(120.0, 0);
    let reg = Registry::with_builtins();
    let plain = key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap();
    p.instruments[0].chain.push(ChainStep::new("weirdnet.gain").flag("invert", true));
    let inverted = key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap();
    assert!(plain.samples().iter().zip(inverted.samples()).all(|(a, b)| *a == -*b));
    p.keys[0].chain.push(ChainStep::new("weirdnet.gain").flag("invert", true));
    let twice = key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap();
    assert_eq!(twice.samples(), plain.samples());
    p.keys[0].chain = vec![ChainStep::new("weirdnet.gain").float("gain_db", -6.0)];
    let quiet = key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap();
    assert!((quiet.peak() / inverted.peak() - 0.501_187).abs() < 1e-4);
    p.keys[0].chain = vec![ChainStep::new("weirdnet.gain").float("gain_db", -6.0)];
    p.keys[0].chain[0].bypass = true;
    assert_eq!(key_sound(&p, KeyId(0), &store, &reg, &spec()).unwrap().unwrap().samples(), inverted.samples());
}

#[test]
fn the_key_target_is_the_processed_sound_alone() {
    let (p, store) = single_hit(120.0, 480);
    let w = run(&p, &store, Target::Key(KeyId(0)), Tail::Keep);
    assert_eq!(w.frames(), 2400);
    assert_eq!(w.to_pcm().samples, decode_wav(&common::kick_wav()).unwrap().samples);
    let none = render(&p, &store, &Registry::with_builtins(), &spec(), &Target::Key(KeyId(1)), Tail::Keep);
    assert!(none.unwrap_err().to_string().contains("no instrument"));
}

#[test]
fn stereo_renders_duplicate_mono_sounds_and_a_pan_chain_separates_them() {
    let (mut p, store) = single_hit(120.0, 0);
    let stereo = RenderSpec::new(common::RATE, 2);
    let reg = Registry::with_builtins();
    let centre = render(&p, &store, &reg, &stereo, &Target::Loop { repeats: 1 }, Tail::Cut).unwrap();
    assert_eq!(centre.channels(), 2);
    assert!(centre.samples().chunks(2).all(|f| f[0] == f[1]));
    p.keys[0].chain.push(ChainStep::new("weirdnet.levels").float("pan", -1.0));
    let left = render(&p, &store, &reg, &stereo, &Target::Loop { repeats: 1 }, Tail::Cut).unwrap();
    assert!(left.samples().chunks(2).all(|f| f[1].abs() < 1e-6) && left.peak() > 0.5);
}

#[test]
fn a_sound_at_another_rate_is_resampled_to_the_render_rate() {
    let mut store = MemoryStore::new();
    let mut p = Project::new("rate");
    p.set_pad_count(1).unwrap();
    let slow = Waveform::new(8_000, 1, vec![0.5f32; 800]).unwrap().to_wav(WavFormat::Pcm16);
    let i = p.add_instrument("slow", store.put(&slow).unwrap());
    p.keys[0].instrument = Some(i);
    let w = key_sound(&p, KeyId(0), &store, &Registry::with_builtins(), &spec()).unwrap().unwrap();
    assert_eq!((w.sample_rate(), w.frames()), (common::RATE, 1600));
}

#[test]
fn keys_without_an_instrument_are_silent_and_bad_input_is_an_error() {
    let (mut p, store) = single_hit(120.0, 0);
    p.loop_.hits.push(Hit::new(KeyId(1), 480)); // key 1 has no instrument
    let w = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
    assert!(w.samples()[Tempo::new(120.0).unwrap().tick_to_frame(480, common::RATE) as usize + 3000..].iter().all(|s| *s == 0.0));
    let reg = Registry::with_builtins();
    let empty = MemoryStore::new();
    assert!(matches!(render(&p, &empty, &reg, &spec(), &Target::Timeline, Tail::Cut), Err(CoreError::MissingContent(_))));
    let mut unknown = p.clone();
    unknown.keys[0].chain.push(ChainStep::new("nope.nothing"));
    assert!(render(&unknown, &store, &reg, &spec(), &Target::Loop { repeats: 1 }, Tail::Cut).is_err());
    assert!(render(&p, &store, &reg, &RenderSpec::new(common::RATE, 3), &Target::Loop { repeats: 1 }, Tail::Cut).is_err());
    assert!(render(&p, &store, &reg, &spec(), &Target::Pass(drummachine_core::PassId(9)), Tail::Cut).is_err());
    let mut broken = p.clone();
    broken.tempo.bpm = 1.0;
    assert!(render(&broken, &store, &reg, &spec(), &Target::Loop { repeats: 1 }, Tail::Cut).is_err());
}

#[test]
fn export_formats_round_trip_through_weirdnet_media() {
    let mut store = MemoryStore::new();
    let p = common::demo_project(&mut store);
    // A mix can pass full scale; the ceiling brings it inside so the formats can be compared.
    let w = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Wrap).limit_peak(-1.0).unwrap();
    let pcm16 = decode_wav(&drummachine_core::render::to_wav(&w, WavFormat::Pcm16)).unwrap();
    assert_eq!(pcm16.samples.len(), w.frames());
    for format in [WavFormat::Pcm24, WavFormat::Float32] {
        let back = Waveform::from_wav(&drummachine_core::render::to_wav(&w, format)).unwrap();
        assert_eq!(back.frames(), w.frames());
        let tolerance = if format == WavFormat::Float32 { 0.0 } else { 2.0 / 8_388_608.0 };
        let worst = back.samples().iter().zip(w.samples()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
        assert!(worst <= tolerance, "{format:?}: worst error {worst}");
    }
}

#[test]
fn steps_at_every_resolution_render_on_their_exact_frames() {
    use drummachine_core::Grid;
    for grid in Grid::ALL {
        let (mut p, store) = single_hit(120.0, 0);
        p.loop_.hits.clear();
        p.set_resolution(grid).unwrap();
        let step = p.loop_.steps() - 1;
        p.toggle_step(KeyId(0), step).unwrap();
        let w = run(&p, &store, Target::Loop { repeats: 1 }, Tail::Cut);
        let at = u64::from(step) * p.loop_.ticks_per_step();
        assert_eq!(first_sound_frame(&w) as u64, Tempo::new(120.0).unwrap().tick_to_frame(at, common::RATE), "{}", grid.name());
    }
}

#[test]
fn a_one_beat_saved_loop_plays_loops_arranges_and_exports_at_its_own_length() {
    let (mut p, store) = single_hit(120.0, 0);
    p.loop_.hits.clear();
    p.set_loop_bars(2).unwrap();
    p.loop_.hits.push(Hit::new(KeyId(0), 4 * 960 + 960 + 240)); // bar 2, beat 2, its second 1/16
    let id = p.save_beats(5, 1, "").unwrap();
    let s = p.saved(id).unwrap().clone();
    assert_eq!((s.name.as_str(), s.beats, s.hits[0].at), ("Bar 2 beat 2", 1, 240));
    // loaded onto the strip it is a one-beat loop; two repeats sound twice, a beat apart
    p.load_saved(id).unwrap();
    assert_eq!(p.loop_.beats, 1);
    let w = run(&p, &store, Target::Loop { repeats: 2 }, Tail::Cut);
    let tempo = Tempo::new(120.0).unwrap();
    assert_eq!(w.frames() as u64, tempo.tick_to_frame(2 * 960, common::RATE));
    assert_eq!(first_sound_frame(&w) as u64, tempo.tick_to_frame(240, common::RATE));
    // on the arrangement, twice in a row a beat apart: both hits are where the clips put them
    p.arrangement.steps_per_bar = 4;
    p.arrange_at(id, Some(0)).unwrap();
    p.arrange_at(id, Some(960)).unwrap();
    let (hits, beats) = p.arrangement_hits();
    assert_eq!(hits.iter().map(|h| h.at).collect::<Vec<_>>(), vec![240, 1200]);
    assert_eq!(beats, 4, "the arrangement still plays a whole bar");
    let w = run(&p, &store, Target::Arrangement, Tail::Cut);
    assert_eq!(first_sound_frame(&w) as u64, tempo.tick_to_frame(240, common::RATE));
    p.validate().unwrap();
}
