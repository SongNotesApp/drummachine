//! The loop bank and the arrangement (R2b): saving, loading, placing, moving, the arrangement as one pattern, files and pads.

use drummachine_core::bank::{SavedId, SavedLoop};
use drummachine_core::render::{LoopSource, RenderSpec, looping_scene};
use drummachine_core::starter::starter_project;
use drummachine_core::{Grid, MemoryStore, Project, TICKS_PER_BEAT, file};
use weirdnet_audio_plugin::Registry;

const BAR: u64 = 4 * TICKS_PER_BEAT as u64;

fn starter() -> (Project, MemoryStore) {
    let mut store = MemoryStore::new();
    let p = starter_project(&mut store).unwrap();
    (p, store)
}

#[test]
fn a_saved_loop_is_a_named_copy_of_the_strip_that_loads_back() {
    let (mut p, _) = starter();
    let first = p.loop_.clone();
    let a = p.save_loop("").unwrap();
    assert_eq!(p.saved(a).unwrap().name, "Loop 1", "an empty name gets a free one");
    p.set_loop_bars(2).unwrap();
    p.set_resolution(Grid::EighthTriplet).unwrap();
    let b = p.save_loop("  Fill  ").unwrap();
    assert_ne!(a, b);
    assert_eq!(p.saved(b).unwrap().name, "Fill");
    assert_eq!((p.saved(b).unwrap().beats(), p.saved(b).unwrap().subdivision), (8, 3));
    p.load_saved(a).unwrap();
    assert_eq!(p.loop_, first, "steps, length and steps per bar come back");
    assert_eq!(p.quantize.grid, Grid::Sixteenth);
    p.rename_saved(a, "Groove").unwrap();
    assert!(p.rename_saved(a, "   ").is_err());
    assert!(p.load_saved(SavedId(99)).is_err());
    p.validate().unwrap();
}

#[test]
fn the_arrangement_lines_loops_up_on_bars_and_plays_them_as_one_pattern() {
    let (mut p, store) = starter();
    let one = p.save_loop("One bar").unwrap();
    p.set_loop_bars(2).unwrap();
    let two = p.save_loop("Two bars").unwrap();
    assert_eq!(p.arrange(one, None).unwrap(), 0);
    assert_eq!(p.arrange(two, None).unwrap(), 1, "after the last clip");
    assert_eq!(p.arrangement.clips[1].bar(), 1);
    assert_eq!(p.arrangement_bars(), 3);
    p.move_clip(1, 4).unwrap();
    assert_eq!(p.arrangement_bars(), 6, "a gap of three bars");
    let (hits, ticks) = p.arrangement_hits();
    assert_eq!(ticks, 6 * BAR, "whole bars end on a bar line, as before");
    let n1 = p.saved(one).unwrap().hits.len();
    assert_eq!(hits.iter().filter(|h| h.at < BAR).count(), n1);
    assert!(hits.iter().all(|h| h.at < BAR || h.at >= 4 * BAR), "nothing in the gap");
    // It plays as a looping scene over its length.
    let spec = RenderSpec::default();
    let scene = looping_scene(&p, &store, &Registry::with_builtins(), &spec, &LoopSource::Arrangement).unwrap();
    assert_eq!(scene.loop_ticks, 6 * BAR);
    // Deleting a saved loop takes its clips with it; an empty arrangement does not play.
    assert_eq!(p.delete_saved(two).unwrap(), 1);
    assert_eq!(p.arrangement.clips.len(), 1);
    p.remove_clip(0).unwrap();
    assert!(looping_scene(&p, &store, &Registry::with_builtins(), &spec, &LoopSource::Arrangement).is_err());
    assert!(p.arrange(SavedId(99), None).is_err());
    p.validate().unwrap();
}

#[test]
fn the_bank_and_the_arrangement_are_saved_and_older_files_have_none() {
    let (mut p, _) = starter();
    let old = file::to_json(&p).unwrap();
    assert!(!old.contains("bank") && !old.contains("arrangement"), "nothing is written while they are empty");
    let id = p.save_loop("Verse").unwrap();
    p.arrange(id, Some(2)).unwrap();
    let back = file::from_json(&file::to_json(&p).unwrap()).unwrap();
    assert_eq!(back.bank, p.bank);
    assert_eq!(back.arrangement, p.arrangement);
    assert!(file::from_json(&old).unwrap().bank.is_empty());
}

#[test]
fn moving_a_saved_loop_keeps_arrangement_clips_by_id() {
    let (mut p, _) = starter();
    let a = p.save_loop("A").unwrap();
    let _b = p.save_loop("B").unwrap();
    let _c = p.save_loop("C").unwrap();
    p.arrange(a, Some(3)).unwrap();
    p.move_saved(a, 2).unwrap();
    assert_eq!(p.bank.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["B", "C", "A"]);
    assert_eq!(p.arrangement.clips[0].saved, a, "clips follow the saved id, not the bank index");
    assert_eq!(p.arrangement.clips[0].bar(), 3);
    p.move_saved(a, 0).unwrap();
    assert_eq!(p.bank.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
    let back = file::from_json(&file::to_json(&p).unwrap()).unwrap();
    assert_eq!(back.bank.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
    assert_eq!(back.arrangement.clips[0].saved, a);
    assert!(p.move_saved(SavedId(99), 0).is_err());
    p.validate().unwrap();
}

#[test]
fn removing_a_pad_drops_its_hits_from_saved_loops_and_bad_references_are_refused() {
    let (mut p, _) = starter();
    let id = p.save_loop("x").unwrap();
    let kick = p.keys[0].id;
    let had = p.saved(id).unwrap().hits.iter().filter(|h| h.key == kick).count();
    assert!(had > 0);
    let r = p.remove_pad(kick).unwrap();
    assert_eq!(r.saved_hits, had);
    p.validate().unwrap();
    let mut bad = p.clone();
    bad.arrangement.clips.push(drummachine_core::Clip::on_bar(SavedId(42), 0));
    assert!(bad.validate().is_err());
}

#[test]
fn a_pass_cell_toggles_inside_the_pass_only() {
    use drummachine_core::model::{Hit, KeyId};
    let mut store = drummachine_core::MemoryStore::new();
    let mut p = drummachine_core::starter::starter_project(&mut store).unwrap();
    let key = KeyId(5);
    let loop_before = p.loop_.hits.clone();
    // a recorded hit, off the grid inside cell 3 (480..720 at 240 ticks a step)
    let id = p.append_pass(vec![Hit { key, at: 480, raw_at: Some(520), length: None }], 4 * 960);
    assert!(!p.toggle_pass_step(id, key, 2).unwrap(), "the recorded hit goes, raw tick or not");
    assert!(p.pass(id).unwrap().hits.is_empty());
    assert!(p.toggle_pass_step(id, key, 2).unwrap());
    assert_eq!(p.pass(id).unwrap().hits, vec![Hit::new(key, 480)]);
    assert!(p.toggle_pass_step(id, key, 16).is_err(), "past the end of a one-bar pass");
    assert!(p.toggle_pass_step(id, KeyId(99), 0).is_err(), "no such key");
    assert_eq!(p.loop_.hits, loop_before, "the loop is untouched");
}

#[test]
fn a_long_arrangement_holds_a_full_song_past_five_hundred_bars() {
    let (mut p, store) = starter();
    let id = p.save_loop("Verse").unwrap();
    let t0 = std::time::Instant::now();
    for bar in 0..500u16 {
        p.arrange(id, Some(bar)).unwrap();
    }
    p.arrange(id, Some(512)).unwrap();
    p.move_clip(p.arrangement.clips.len() - 1, 1000).unwrap();
    p.validate().unwrap();
    assert!(p.arrangement.clips.len() > 256, "no clip-count cap");
    assert_eq!(p.arrangement_bars(), 1001);
    let (hits, ticks) = p.arrangement_hits();
    assert_eq!(ticks, 1001 * BAR);
    assert!(!hits.is_empty());
    let far = hits.iter().any(|h| h.at >= 1000 * BAR);
    assert!(far, "hits reach the clip that starts at bar 1000");
    let json = file::to_json(&p).unwrap();
    let back = file::from_json(&json).unwrap();
    assert_eq!(back.arrangement.clips.len(), p.arrangement.clips.len());
    assert_eq!(back.arrangement_bars(), 1001);
    let spec = RenderSpec::default();
    let scene = looping_scene(&p, &store, &Registry::with_builtins(), &spec, &LoopSource::Arrangement).unwrap();
    assert_eq!(scene.loop_ticks, 1001 * BAR);
    assert!(
        t0.elapsed() < std::time::Duration::from_millis(500),
        "building, saving and looping a 500+ bar arrangement stays quick: {:?}",
        t0.elapsed()
    );
    if let Ok(dir) = std::env::var("DM_LONG_PROJECT") {
        let mut store = MemoryStore::new();
        let mut shot = starter_project(&mut store).unwrap();
        let id = shot.save_loop("Verse").unwrap();
        for bar in (0..=500).step_by(50) {
            shot.arrange(id, Some(bar as u16)).unwrap();
        }
        file::save(std::path::Path::new(&dir), &shot, &store).unwrap();
    }
}

#[test]
fn a_clip_can_start_on_a_fraction_of_a_bar_and_overlapping_clips_mix() {
    let (mut p, _) = starter();
    let one = p.save_loop("One bar").unwrap();
    // whole bars convert exactly, and a clip on a bar line still writes the old `{saved, bar}` shape
    p.arrange(one, Some(2)).unwrap();
    assert_eq!(p.arrangement.clips[0].at, 2 * BAR);
    let json = serde_json::to_string(&p.arrangement).unwrap();
    assert!(json.contains("\"bar\":2") && !json.contains("\"at\"") && !json.contains("steps_per_bar"), "{json}");
    let old: drummachine_core::Arrangement = serde_json::from_str(&format!("{{\"clips\":[{{\"saved\":{},\"bar\":3}}]}}", one.0)).unwrap();
    assert_eq!((old.clips[0].at, old.steps_per_bar), (3 * BAR, 1), "a file from before fractions reads as whole bars");
    // a quarter of a bar (one beat) in, and an eighth triplet in
    p.set_arrangement_division(12).unwrap();
    assert_eq!(p.arrangement.step_ticks(), BAR / 12);
    assert_eq!(p.arrangement.snap(BAR / 12 * 5 + 10), BAR / 12 * 5);
    assert_eq!(p.arrangement.snap(BAR / 12 * 5 + BAR / 24 + 1), BAR / 12 * 6);
    let beat = p.arrange_at(one, Some(TICKS_PER_BEAT as u64)).unwrap();
    assert_eq!(p.arrangement.clips[beat].bar(), 0);
    p.move_clip_to(beat, BAR + BAR / 12).unwrap();
    assert!(p.set_arrangement_division(7).is_err() && p.set_arrangement_division(0).is_err());
    assert_eq!(p.arrangement_bars(), 3, "the clip on bar 3 ends it");
    p.validate().unwrap();
    let back = file::from_json(&file::to_json(&p).unwrap()).unwrap();
    assert_eq!(back.arrangement, p.arrangement, "the fractional start and the division round-trip");
    // playback and export read the same pattern: hits shifted by the exact ticks, overlaps mixed
    p.move_clip_to(beat, BAR / 12).unwrap();
    p.move_clip(0, 0).unwrap();
    let (hits, ticks) = p.arrangement_hits();
    let first = p.saved(one).unwrap().hits.iter().map(|h| h.at).min().unwrap();
    assert!(hits.iter().any(|h| h.at == first), "the clip on the bar line");
    assert!(hits.iter().any(|h| h.at == first + BAR / 12), "the clip a twelfth in");
    assert!(hits.len() > p.saved(one).unwrap().hits.len(), "overlapping clips both sound");
    assert_eq!(ticks, BAR + BAR / 12, "the offset clip runs a twelfth of a bar past bar 1, and the arrangement ends exactly there");
    assert!(hits.windows(2).all(|w| (w[0].at, w[0].key) < (w[1].at, w[1].key)), "sorted, no duplicates");
}

#[test]
fn a_loop_range_reads_old_whole_beats_and_keeps_fractions() {
    use drummachine_core::model::LoopRange;
    let old: LoopRange = serde_json::from_str("{\"start_beats\":4,\"end_beats\":12,\"on\":true}").unwrap();
    assert_eq!(old, LoopRange::beats(4, 12, true));
    assert_eq!(serde_json::to_string(&old).unwrap(), "{\"start_beats\":4,\"end_beats\":12,\"on\":true}", "on the beat it writes the old shape");
    let r = LoopRange { start: BAR + BAR / 16 * 3, end: 2 * BAR + 100, on: true };
    let json = serde_json::to_string(&r).unwrap();
    assert!(json.contains("\"start_beats\":4") && json.contains("\"end_beats\":9"), "an older build reads the beats around it: {json}");
    assert_eq!(serde_json::from_str::<LoopRange>(&json).unwrap(), r);
}

#[test]
fn whole_beat_lengths_from_older_files_read_exactly_and_short_ones_add_ticks() {
    use drummachine_core::model::{Loop, Pass};
    // as written before 2026-12-10: beats only
    let s: SavedLoop = serde_json::from_str(r#"{"id":3,"name":"old","beats":3,"subdivision":4,"hits":[]}"#).unwrap();
    assert_eq!((s.length, s.beats(), s.steps()), (3 * 960, 3, 12));
    let l: Loop = serde_json::from_str(r#"{"beats":8,"subdivision":4,"hits":[]}"#).unwrap();
    assert_eq!(l.length, 8 * 960);
    let p: Pass = serde_json::from_str(r#"{"id":0,"hits":[],"loop_beats":2}"#).unwrap();
    assert_eq!(p.length, 2 * 960);
    // whole beats are written as before, with no ticks
    assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"id":3,"name":"old","beats":3,"subdivision":4,"hits":[]}"#);
    assert_eq!(serde_json::to_string(&p).unwrap(), r#"{"id":0,"hits":[],"loop_beats":2}"#);
    // one 1/64 step: beats rounded up (what an older build reads) and the exact ticks
    let short = SavedLoop { length: 60, subdivision: 16, ..s.clone() };
    let text = serde_json::to_string(&short).unwrap();
    assert_eq!(text, r#"{"id":3,"name":"old","beats":1,"subdivision":16,"hits":[],"ticks":60}"#);
    assert_eq!(serde_json::from_str::<SavedLoop>(&text).unwrap(), short);
    let pass = Pass { length: 2 * 960 + 160, ..p };
    let text = serde_json::to_string(&pass).unwrap();
    assert!(text.contains(r#""loop_beats":3"#) && text.contains(r#""loop_ticks":2080"#), "{text}");
    assert_eq!(serde_json::from_str::<Pass>(&text).unwrap(), pass);
}
