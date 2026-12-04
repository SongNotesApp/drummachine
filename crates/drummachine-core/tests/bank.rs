//! The loop bank and the arrangement (R2b): saving, loading, placing, moving, the arrangement as one pattern, files and pads.

use drummachine_core::bank::SavedId;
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
    assert_eq!((p.saved(b).unwrap().beats, p.saved(b).unwrap().subdivision), (8, 3));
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
    assert_eq!(p.arrangement.clips[1].bar, 1);
    assert_eq!(p.arrangement_bars(), 3);
    p.move_clip(1, 4).unwrap();
    assert_eq!(p.arrangement_bars(), 6, "a gap of three bars");
    let (hits, beats) = p.arrangement_hits();
    assert_eq!(beats, 24);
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
    bad.arrangement.clips.push(drummachine_core::Clip { saved: SavedId(42), bar: 0 });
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
    let id = p.append_pass(vec![Hit { key, at: 480, raw_at: Some(520), length: None }], 4);
    assert!(!p.toggle_pass_step(id, key, 2).unwrap(), "the recorded hit goes, raw tick or not");
    assert!(p.pass(id).unwrap().hits.is_empty());
    assert!(p.toggle_pass_step(id, key, 2).unwrap());
    assert_eq!(p.pass(id).unwrap().hits, vec![Hit::new(key, 480)]);
    assert!(p.toggle_pass_step(id, key, 16).is_err(), "past the end of a one-bar pass");
    assert!(p.toggle_pass_step(id, KeyId(99), 0).is_err(), "no such key");
    assert_eq!(p.loop_.hits, loop_before, "the loop is untouched");
}
