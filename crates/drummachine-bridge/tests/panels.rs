//! The phone panels' API (P7) end to end on a silent engine: undo, bars, steps per bar, typed values, adding and removing pads,
//! the pad sheet's plugin chain and settings, and the timeline. Its own file, so its own process and session.

use drummachine_bridge::api::*;

#[test]
fn the_phone_panels_drive_the_session() {
    let dir = std::env::temp_dir().join(format!("dm-panels-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    start_engine(dir.to_string_lossy().into_owned(), true).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.bars, s.resolution.as_str(), s.undo_label.as_str(), s.max_pads), (1, "1/16", "", 64));
    assert!(s.read_only.is_empty());
    assert!(!undo().unwrap(), "nothing to undo yet");

    // Undo takes back any change, not only a pass.
    let before = snapshot().unwrap().grid[2 * 16 + 3];
    toggle_step(2, 3).unwrap();
    assert!(!snapshot().unwrap().undo_label.is_empty());
    assert!(undo().unwrap());
    assert_eq!(snapshot().unwrap().grid[2 * 16 + 3], before);

    // Bars: nudged and typed, held to 1 to 16.
    nudge_bars(1).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.bars, s.steps), (2, 32));
    assert!(type_value("bars".into(), 0, 0, String::new(), "40".into()).unwrap());
    assert_eq!(snapshot().unwrap().bars, 16);
    assert!(type_value("bars".into(), 0, 0, String::new(), "1".into()).unwrap());
    nudge_bars(-3).unwrap();
    assert_eq!(snapshot().unwrap().bars, 1);

    // Steps per bar.
    assert_eq!(resolutions(), ["1/4", "1/8", "1/16", "1/32", "1/64", "1/8T", "1/16T"]);
    set_resolution("1/8T".into()).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.resolution.as_str(), s.steps), ("1/8T", 12));
    assert_eq!(s.grid.len(), s.pads.len() * 12);
    set_resolution("1/7".into()).unwrap();
    assert!(snapshot().unwrap().message.contains("no grid 1/7"));
    set_resolution("1/16".into()).unwrap();

    // Typed values: tempo, the recording delay, a pad name; text that is not a value is refused.
    assert!(type_value("tempo".into(), 0, 0, String::new(), "128.5".into()).unwrap());
    assert_eq!(snapshot().unwrap().bpm, 128.5);
    assert!(type_value("latency".into(), 0, 0, String::new(), "900".into()).unwrap());
    assert_eq!(snapshot().unwrap().latency_ms, 500.0);
    assert!(!type_value("latency".into(), 0, 0, String::new(), "soon".into()).unwrap());
    assert!(type_value("name".into(), 1, 0, String::new(), "Snare 2".into()).unwrap());
    assert_eq!(snapshot().unwrap().pads[1].label, "Snare 2");
    assert!(!type_value("colour".into(), 0, 0, String::new(), "1".into()).unwrap());

    // Pads: added, removed, counted; undo brings a removed pad back.
    let n = snapshot().unwrap().pads.len();
    assert_eq!(add_pad().unwrap(), Some(n as u32));
    assert_eq!(snapshot().unwrap().pads.len(), n + 1);
    remove_pad(0).unwrap();
    assert_eq!(snapshot().unwrap().pads.len(), n);
    assert!(undo().unwrap());
    assert_eq!(snapshot().unwrap().pads[0].label, "Kick");
    assert!(type_value("pads".into(), 0, 0, String::new(), "4".into()).unwrap());
    assert_eq!(snapshot().unwrap().pads.len(), 4);
    assert!(undo().unwrap());
    assert_eq!(snapshot().unwrap().pads.len(), n + 1);

    // The pad sheet: a sound's waveform, the chain, a plugin added, its settings set three ways, bypassed, moved, removed.
    let d = pad_detail(0).unwrap().unwrap();
    assert!(d.has_sound && d.peaks.len() == 96 && d.peaks.iter().any(|p| *p > 0.0));
    assert!(pad_detail(999).unwrap().is_none());
    let ids = plugin_ids().unwrap();
    assert!(!ids.is_empty());
    let chain = d.plugins.len();
    let id = ids.iter().find(|i| i.ends_with("gain")).unwrap_or(&ids[0]).clone();
    add_plugin(0, id.clone()).unwrap();
    let d = pad_detail(0).unwrap().unwrap();
    assert_eq!(d.plugins.len(), chain + 1);
    let added = &d.plugins[chain];
    assert_eq!(added.id, id);
    let at = chain as u32;
    if let Some(p) = added.params.iter().find(|p| p.kind == "float") {
        assert!(type_value("param".into(), 0, at, p.name.clone(), number(p.min - 1.0)).unwrap());
        assert_eq!(setting(0, chain, &p.name).number, p.min, "a typed value below the range is held to it");
        set_param_number(0, at, p.name.clone(), p.max + 10.0).unwrap();
        assert_eq!(setting(0, chain, &p.name).number, p.max, "so is a slider beyond it");
        assert!(!type_value("param".into(), 0, at, "no such".into(), "1".into()).unwrap());
    }
    toggle_bypass(0, at).unwrap();
    assert!(pad_detail(0).unwrap().unwrap().plugins[chain].bypass);
    if chain > 0 {
        move_plugin(0, at, 0).unwrap();
        assert_eq!(pad_detail(0).unwrap().unwrap().plugins[0].id, id);
        move_plugin(0, 0, at).unwrap();
    }
    remove_plugin(0, at).unwrap();
    assert_eq!(pad_detail(0).unwrap().unwrap().plugins.len(), chain);

    // Every kind of setting in the registry can be set through the bridge.
    for id in &ids {
        add_plugin(1, id.clone()).unwrap();
        let d = pad_detail(1).unwrap().unwrap();
        let at = d.plugins.len() - 1;
        for p in &d.plugins[at].params {
            match p.kind.as_str() {
                "bool" => {
                    set_param_on(1, at as u32, p.name.clone(), !p.on).unwrap();
                    assert_eq!(setting(1, at, &p.name).on, !p.on);
                }
                "choice" => {
                    let last = p.choices.last().unwrap().clone();
                    set_param_choice(1, at as u32, p.name.clone(), last.clone()).unwrap();
                    assert_eq!(setting(1, at, &p.name).choice, last);
                }
                _ => assert!(p.min <= p.number && p.number <= p.max && !p.text.is_empty()),
            }
        }
        remove_plugin(1, at as u32).unwrap();
    }

    // The timeline: nothing recorded, and a pass that does not exist changes nothing.
    assert!(timeline().unwrap().is_empty());
    toggle_pass_muted(7).unwrap();
    delete_pass(7).unwrap();
    // Cloning bar 1 of a one-bar loop makes two bars; a bar that does not exist changes nothing.
    let bars = snapshot().unwrap().bars;
    clone_bar(0).unwrap();
    assert_eq!(snapshot().unwrap().bars, bars + 1);
    clone_bar(99).unwrap();
    assert_eq!(snapshot().unwrap().bars, bars + 1);
    assert!(undo().unwrap());
    assert_eq!(snapshot().unwrap().bars, bars);
    // A section of bars: pick bars 1-2 of a three-bar loop, move it later, save it, delete it; Undo takes each back.
    nudge_bars(2).unwrap();
    let bars = snapshot().unwrap().bars;
    assert_eq!(bars, 3);
    pick_bar(0, false).unwrap();
    pick_bar(1, true).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.section_start, s.section_bars), (0, 2));
    move_bar_section(1).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.section_start, s.section_bars, s.undo_label.as_str()), (1, 2, "moving the bars"));
    save_bar_section().unwrap();
    assert_eq!(snapshot().unwrap().undo_label, "saving the bars");
    delete_bar_section().unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.bars, s.section_bars), (1, 0));
    assert!(undo().unwrap() && undo().unwrap() && undo().unwrap());
    assert_eq!(snapshot().unwrap().bars, 3);
    // Beats 2-3 of bar 1 (steps 4-11 at 1/16) saved as a two-beat loop; picking bars takes their place.
    pick_steps(11, 4).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.step_section_start, s.step_section_steps, s.section_bars), (4, 8, 0));
    assert_eq!(s.step_section_text, "Bar 1 beats 2\u{2013}3 (2 beats)");
    save_step_section().unwrap();
    assert_eq!(snapshot().unwrap().undo_label, "saving the steps");
    assert!(undo().unwrap());
    // one step off the beat at 1/64
    set_resolution("1/64".into()).unwrap();
    pick_steps(18, 18).unwrap();
    let s = snapshot().unwrap();
    assert_eq!((s.step_section_start, s.step_section_steps, s.step_section_text.as_str()), (18, 1, "Bar 1 beat 2 step 3 \u{b7} 1/64"));
    save_step_section().unwrap();
    assert_eq!(snapshot().unwrap().undo_label, "saving the steps");
    assert!(undo().unwrap() && undo().unwrap());
    pick_bar(2, false).unwrap();
    assert_eq!(snapshot().unwrap().step_section_steps, 0);
    clear_bar_section().unwrap();
    assert_eq!(snapshot().unwrap().section_bars, 0);
    nudge_bars(-2).unwrap();
    // The arrangement: a bar, its exact length, the divisions to choose from, and clips moved to the division by ticks.
    save_loop(String::new()).unwrap();
    let bar_id = bank().unwrap()[0].id;
    arrange_saved(bar_id).unwrap();
    let a = arrangement_info().unwrap();
    assert_eq!((a.division, a.length.as_str(), a.ticks), (1, "1 bar", 3840));
    let labels: Vec<_> = a.divisions.iter().map(|d| (d.steps, d.label.as_str())).collect();
    assert_eq!(
        labels,
        [
            (1, "Bar \u{b7} 1"),
            (4, "1/4 \u{b7} 4"),
            (8, "1/8 \u{b7} 8"),
            (12, "1/8T \u{b7} 12"),
            (16, "1/16 \u{b7} 16"),
            (24, "1/16T \u{b7} 24"),
            (32, "1/32 \u{b7} 32"),
            (64, "1/64 \u{b7} 64")
        ]
    );
    set_arrangement_division(64).unwrap();
    assert_eq!(arrangement_info().unwrap().division, 64);
    move_clip_to(0, 3840 + 89).unwrap(); // a raw tick: it snaps to 60
    assert!((arrangement().unwrap()[0].at - (3840.0 + 60.0) / 3840.0).abs() < 1e-9);
    let a = arrangement_info().unwrap();
    assert_eq!((a.length.as_str(), a.ticks), ("2 bars + 1/64", 3840 + 60 + 3840));
    nudge_clip_steps(0, 2).unwrap();
    assert_eq!(arrangement_info().unwrap().length, "2 bars + 3 \u{d7} 1/64");
    nudge_clip_steps(0, -1000).unwrap();
    assert_eq!(arrangement_info().unwrap().length, "1 bar");
    set_arrangement_division(0).unwrap(); // refused, said in the status line, nothing changes
    assert_eq!(arrangement_info().unwrap().division, 64);
    // The arrangement's loop range: set, previewed, toggled and cleared, in 1/64 and triplets, while another view plays.
    let none = arrangement_info().unwrap().loop_range;
    assert!(!none.set && !none.on && none.label.is_empty());
    let p = arrangement_loop_preview(3840 + 61, 3840 + 3 * 60 + 29).unwrap(); // 1/64 now
    assert_eq!((p.start, p.end, p.label.as_str()), (3900, 4020, "Loop bar 2 + 1/64 to bar 2 + 3/64"));
    assert!(!arrangement_info().unwrap().loop_range.set, "a preview changes nothing");
    set_arrangement_loop(3840 + 61, 3840 + 3 * 60 + 29).unwrap();
    let r = arrangement_info().unwrap().loop_range;
    assert_eq!((r.set, r.on, r.start, r.end), (true, true, 3900, 4020));
    assert_eq!(r.label, "Loop bar 2 + 1/64 to bar 2 + 3/64");
    set_arrangement_division(12).unwrap(); // 1/8T: a step is 320 ticks
    set_arrangement_loop(3840 + 200, 2 * 3840 - 100).unwrap();
    let r = arrangement_info().unwrap().loop_range;
    assert_eq!((r.start, r.end, r.label.as_str()), (3840 + 320, 2 * 3840, "Loop bar 2 + 1/12 to bar 3"));
    // dragged out right to left it reads the same
    assert_eq!(arrangement_loop_preview(2 * 3840 - 100, 3840 + 200).unwrap().label, r.label);
    toggle_arrangement_loop().unwrap();
    let r = arrangement_info().unwrap().loop_range;
    assert_eq!((r.set, r.on), (true, false), "off keeps the range");
    toggle_arrangement_loop().unwrap();
    assert!(arrangement_info().unwrap().loop_range.on);
    clear_arrangement_loop().unwrap();
    assert!(!arrangement_info().unwrap().loop_range.set);
    set_arrangement_division(64).unwrap();
    // Selecting a pass that does not exist leaves the strip on the step loop, and it still edits it.
    select_pass(Some(7)).unwrap();
    let s = snapshot().unwrap();
    assert_eq!(s.strip_pass, 0);
    assert_eq!(s.steps, s.beats * s.subdivision);
    select_pass(None).unwrap();
    assert!(collab_status().contains("Not in a session"));
    std::fs::remove_dir_all(&dir).unwrap();
}

fn setting(pad: u32, index: usize, name: &str) -> ParamInfo {
    pad_detail(pad).unwrap().unwrap().plugins.swap_remove(index).params.into_iter().find(|p| p.name == name).unwrap()
}

fn number(x: f64) -> String {
    if x == x.round() { format!("{}", x as i64) } else { format!("{x}") }
}
