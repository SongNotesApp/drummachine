//! Bars of the loop strip: a clone goes on the end, and sections of bars move, save to the bank and delete.

use drummachine_core::model::BAR_TICKS;
use drummachine_core::{Hit, KeyId, Loop, MemoryStore, Project};

/// The starter kit with a loop of `bars` bars where pad 1 has a step on step `bar` of each bar (bar 1 on step 0, bar 2 on step 1...),
/// so every bar can be told apart, plus a recorded pass.
fn marked(bars: u16) -> (Project, KeyId) {
    let mut store = MemoryStore::new();
    let mut p = drummachine_core::starter::starter_project(&mut store).unwrap();
    p.loop_.hits.clear();
    p.set_loop_bars(bars).unwrap();
    let k = p.keys[1].id;
    for b in 0..u32::from(bars) {
        p.toggle_step(k, b * 16 + b).unwrap();
    }
    p.append_pass(vec![Hit::new(k, 5)], 4);
    (p, k)
}

/// For each bar of the loop, which bar's mark it holds (the step of pad `k` in it), or None.
fn marks(p: &Project, k: KeyId) -> Vec<Option<u32>> {
    let bars = u32::from(p.loop_.beats / 4);
    (0..bars).map(|b| (0..16).find(|s| p.step_is_on(k, b * 16 + s))).collect()
}

#[test]
fn a_cloned_bar_goes_on_the_end_and_the_others_stay() {
    let (mut p, k) = marked(3);
    let passes = p.passes.clone();
    assert_eq!(p.clone_bar(0).unwrap(), 3, "the copy is bar 4");
    assert_eq!(marks(&p, k), vec![Some(0), Some(1), Some(2), Some(0)]);
    assert_eq!(p.passes, passes, "passes are not touched");
    p.validate().unwrap();
    assert!(p.clone_bar(4).is_err(), "there is no bar 5");
    p.set_loop_bars(Loop::MAX_BARS).unwrap();
    assert!(p.clone_bar(0).is_err(), "16 bars at most");
}

#[test]
fn a_clone_keeps_the_recorded_time_and_length_of_its_hits() {
    let (mut p, k) = marked(2);
    p.loop_.hits.push(Hit { key: k, at: BAR_TICKS + 600, raw_at: Some(BAR_TICKS + 590), length: Some(120) });
    p.loop_.hits.sort_by_key(|h| (h.at, h.key));
    p.clone_bar(1).unwrap();
    let copy = p.loop_.hits.iter().find(|h| h.at == 2 * BAR_TICKS + 600).expect("copied into bar 3");
    assert_eq!((copy.raw_at, copy.length), (Some(2 * BAR_TICKS + 590), Some(120)));
}

#[test]
fn a_section_moves_later_and_earlier_and_the_loop_keeps_its_length() {
    let (mut p, k) = marked(5);
    let passes = p.passes.clone();
    p.move_bars(1, 2, 3).unwrap(); // bars 2-3 to the end
    assert_eq!(marks(&p, k), vec![Some(0), Some(3), Some(4), Some(1), Some(2)]);
    assert_eq!(p.loop_.beats, 20);
    p.move_bars(3, 2, 0).unwrap(); // and to the front
    assert_eq!(marks(&p, k), vec![Some(1), Some(2), Some(0), Some(3), Some(4)]);
    p.move_bars(0, 1, 0).unwrap(); // where it is: nothing changes
    assert_eq!(marks(&p, k), vec![Some(1), Some(2), Some(0), Some(3), Some(4)]);
    assert_eq!(p.passes, passes);
    assert!(p.loop_.hits.windows(2).all(|w| (w[0].at, w[0].key) <= (w[1].at, w[1].key)), "sorted");
    p.validate().unwrap();
    assert!(p.move_bars(0, 2, 4).is_err(), "would run past the end");
    assert!(p.move_bars(4, 2, 0).is_err(), "there is no bar 6");
    assert!(p.move_bars(0, 0, 1).is_err(), "an empty section");
}

#[test]
fn a_moved_section_keeps_its_hits_on_the_same_steps_with_their_recorded_time() {
    let (mut p, k) = marked(3);
    p.loop_.hits.push(Hit { key: k, at: 2 * BAR_TICKS + 600, raw_at: Some(2 * BAR_TICKS + 590), length: None });
    p.move_bars(2, 1, 0).unwrap();
    let h = p.loop_.hits.iter().find(|h| h.at == 600).expect("moved into bar 1");
    assert_eq!(h.raw_at, Some(590));
}

#[test]
fn a_deleted_section_takes_its_steps_and_the_later_bars_move_up() {
    let (mut p, k) = marked(4);
    let passes = p.passes.clone();
    p.delete_bars(1, 2).unwrap();
    assert_eq!(p.loop_.beats, 8);
    assert_eq!(marks(&p, k), vec![Some(0), Some(3)]);
    assert_eq!(p.passes, passes);
    p.validate().unwrap();
    assert!(p.delete_bars(0, 2).is_err(), "a loop keeps one bar");
    assert!(p.delete_bars(1, 2).is_err(), "there is no bar 3");
}

#[test]
fn a_saved_section_is_a_bank_loop_of_its_bars_from_the_start() {
    let (mut p, k) = marked(4);
    let before = p.loop_.clone();
    let id = p.save_bars(2, 2, "").unwrap();
    assert_eq!(p.loop_, before, "the strip is unchanged");
    let s = p.saved(id).unwrap().clone();
    assert_eq!((s.name.as_str(), s.beats, s.subdivision), ("Bars 3\u{2013}4", 8, before.subdivision));
    assert!(s.hits.iter().all(|h| h.key != k || h.at < 2 * BAR_TICKS));
    assert_eq!(s.hits.iter().filter(|h| h.key == k).map(|h| h.at).collect::<Vec<_>>(), vec![2 * 240, BAR_TICKS + 3 * 240]);
    // the same bars again get a free name; one bar is "Bar N"; a given name is used
    {
        let id = p.save_bars(2, 2, " ").unwrap();
        assert_eq!(p.saved(id).unwrap().name, "Bars 3\u{2013}4 (2)");
    }
    {
        let id = p.save_bars(0, 1, "").unwrap();
        assert_eq!(p.saved(id).unwrap().name, "Bar 1");
    }
    {
        let id = p.save_bars(0, 4, "Verse").unwrap();
        assert_eq!(p.saved(id).unwrap().name, "Verse");
    }
    // it loads back as a loop of its own
    p.load_saved(id).unwrap();
    assert_eq!(marks(&p, k), vec![Some(2), Some(3)]);
    p.validate().unwrap();
    assert!(p.save_bars(3, 2, "").is_err(), "there is no bar 5");
}

#[test]
fn sections_need_whole_bars() {
    let (mut p, _) = marked(2);
    p.set_loop_shape(6, 4).unwrap();
    assert!(p.clone_bar(0).is_err());
    assert!(p.move_bars(0, 1, 1).is_err());
    assert!(p.delete_bars(0, 1).is_err());
    assert!(p.save_bars(0, 1, "").is_err());
}

#[test]
fn a_project_with_edited_bars_round_trips_through_json() {
    let (mut p, _) = marked(4);
    p.clone_bar(1).unwrap();
    p.move_bars(0, 2, 3).unwrap();
    p.save_bars(1, 2, "").unwrap();
    p.delete_bars(4, 1).unwrap();
    let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
    back.validate().unwrap();
}
