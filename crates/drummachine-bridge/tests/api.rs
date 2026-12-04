//! The bridge API end to end on a silent engine: one process, one session, so the whole story is one test.

use drummachine_bridge::api::*;

#[test]
fn the_phone_api_drives_the_session() {
    let dir = std::env::temp_dir().join(format!("dm-bridge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(snapshot().is_err(), "nothing works before the engine starts");
    let audio = start_engine(dir.to_string_lossy().into_owned(), true).unwrap();
    assert_eq!(audio, "no audio output at 48000 Hz");
    assert_eq!(start_engine("ignored".into(), true).unwrap(), audio, "a second start changes nothing");

    let s = snapshot().unwrap();
    assert_eq!((s.pads.len(), s.steps, s.beats), (8, 16, 4));
    assert_eq!(s.grid.len(), 8 * 16);
    assert!(s.pads[0].label == "Kick" && s.pads[0].has_sound);
    assert!(!s.playing && s.playhead == 0.0 && s.playhead_beats == 0.0 && !s.armed && !s.dirty);
    assert_eq!(s.bpm, 100.0);

    // Several fingers: three pads lit together, each lifted alone.
    pad_down(0).unwrap();
    pad_down(1).unwrap();
    pad_down(2).unwrap();
    let s = snapshot().unwrap();
    assert!(s.pads[0].lit && s.pads[1].lit && s.pads[2].lit && !s.pads[5].lit);
    pad_up(1).unwrap();
    assert!(snapshot().unwrap().pads[0].lit);
    release_all().unwrap();
    pad_up(0).unwrap(); // a lift for a finger that is not down is ignored
    pad_down(99).unwrap(); // and so is a pad that does not exist

    // Transport and tempo.
    toggle_play().unwrap();
    assert!(snapshot().unwrap().playing);
    toggle_play().unwrap();
    stop().unwrap();
    nudge_bpm(5).unwrap();
    assert_eq!(snapshot().unwrap().bpm, 105.0);
    assert!(set_bpm_text("96".into()).unwrap());
    assert_eq!(snapshot().unwrap().bpm, 96.0);
    assert!(!set_bpm_text("fast".into()).unwrap());
    assert!(snapshot().unwrap().message.contains("not a tempo"));
    assert!(set_bpm_text("999".into()).unwrap());
    assert_eq!(snapshot().unwrap().bpm, 400.0);
    set_bpm_text("96".into()).unwrap();

    // Steps.
    let before = snapshot().unwrap().grid[3 * 16 + 5];
    toggle_step(3, 5).unwrap();
    assert_eq!(snapshot().unwrap().grid[3 * 16 + 5], !before);
    assert!(snapshot().unwrap().dirty);

    // Arm and undo with nothing recorded.
    toggle_arm().unwrap();
    assert!(snapshot().unwrap().armed);
    toggle_arm().unwrap();
    undo_pass().unwrap();
    assert_eq!(snapshot().unwrap().message, "No pass to undo");

    // Export and save into the files folder.
    let wav = dir.join("mix.wav");
    export_mix(wav.to_string_lossy().into_owned()).unwrap();
    assert_eq!(&std::fs::read(&wav).unwrap()[..4], b"RIFF");
    save_project().unwrap();
    assert!(dir.join("project").join("project.json").exists());
    assert_eq!(snapshot().unwrap().message, "Saved");
    assert!(!snapshot().unwrap().dirty);
    std::fs::remove_dir_all(&dir).unwrap();
}
