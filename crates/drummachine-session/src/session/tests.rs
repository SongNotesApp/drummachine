use super::*;
use drummachine_core::hotkeys::Modifiers;
use drummachine_core::model::Param;
use drummachine_core::quantize::Grid;
use drummachine_core::record::RecordMode;
use drummachine_core::starter::starter_project;
use drummachine_core::{Hit, MemoryStore};
use weirdnet_audio_engine::{AudioSink, EngineOptions, ManualSink, SinkConfig, SinkHandle};
use weirdnet_audio_plugin::Registry;

const NONE: Modifiers = Modifiers::NONE;
const CTRL: Modifiers = Modifiers { control: true, shift: false, alt: false, platform: false };
const LOOP_FRAMES: usize = 115_200; // 4 beats at 100 BPM and 48 kHz

struct Rig {
    session: Session,
    sink: ManualSink,
    _running: SinkHandle,
}

fn rig_with(probe: bool, stepped_clock: bool) -> Rig {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let config = SinkConfig::new(48_000, 2);
    let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
    live.set_project(&project, &store, &Registry::with_builtins()).unwrap();
    let mut sink = ManualSink::new();
    let running = sink.start(config, audio.into_render()).unwrap();
    let mut session = Session::new(live, project, Box::new(store), probe);
    if stepped_clock {
        // Presses happen at the start of the last block that was rendered: no wall-clock time in the test.
        session = session.with_clock(|live| live.timing().callback_ns);
    }
    Rig { session, sink, _running: running }
}

fn rig(probe: bool) -> Rig {
    rig_with(probe, false)
}

impl Rig {
    fn block(&mut self, frames: usize) -> f32 {
        let b = self.sink.render_block(frames).unwrap().to_vec();
        self.session.poll();
        b.iter().fold(0.0f32, |m, s| m.max(s.abs()))
    }

    /// Renders `frames` in blocks of 1000, polling after each.
    fn run(&mut self, frames: usize) {
        let mut left = frames;
        while left > 0 {
            let n = left.min(1000);
            self.block(n);
            left -= n;
        }
    }

    fn tap(&mut self, key: &str) {
        self.session.key_down(key, NONE, false);
        self.session.key_up(key, NONE);
    }
}

#[test]
fn the_starter_has_eight_pads_with_keys_and_labels() {
    let r = rig(false);
    assert_eq!(r.session.pad_count(), 8);
    assert_eq!(r.session.pad_key(0), Some("z"));
    assert!(!r.session.pad_label(0).is_empty());
    assert!(r.session.pad_is_gate(3));
    assert!(!r.session.pad_is_gate(0));
    assert!(r.session.pad_has_sound(0));
    assert_eq!(r.session.bpm(), 100.0);
}

#[test]
fn a_hot_key_press_sounds_in_the_next_block_and_lights_the_pad_until_it_ends() {
    let mut r = rig(false);
    assert_eq!(r.block(256), 0.0, "stopped and silent");
    r.session.key_down("z", NONE, false);
    assert!(r.session.is_lit(0), "held keys light the pad at once");
    assert!(r.block(256) > 0.0, "the press sounds in the next block");
    r.session.key_up("z", NONE);
    assert!(r.session.is_lit(0), "a one-shot keeps ringing after the key is up");
    for _ in 0..200 {
        r.block(1024);
    }
    assert!(!r.session.is_lit(0), "the pad goes dark when its sound has run out");
}

#[test]
fn a_gate_pad_plays_while_held_and_fades_when_released() {
    let mut r = rig(false);
    r.session.key_down("v", NONE, false);
    for _ in 0..2 {
        assert!(r.block(1024) > 0.0, "a held gate pad keeps sounding while its sample lasts");
    }
    r.session.key_up("v", NONE);
    for _ in 0..4 {
        r.block(1024);
    }
    assert_eq!(r.block(1024), 0.0);
    assert!(!r.session.is_lit(3));
}

#[test]
fn mouse_down_presses_and_mouse_up_releases_even_off_the_pad() {
    let mut r = rig(false);
    r.session.mouse_down(3);
    assert!(r.session.is_lit(3));
    assert!(r.block(1024) > 0.0);
    r.session.mouse_up();
    for _ in 0..8 {
        r.block(1024);
    }
    assert_eq!(r.block(1024), 0.0, "the gate released");
    assert!(!r.session.is_lit(3));
    r.session.mouse_down(99);
    r.session.mouse_up();
}

#[test]
fn focus_loss_and_modifier_changes_release_held_pads() {
    let mut r = rig(false);
    r.session.key_down("v", NONE, false);
    r.block(1024);
    r.session.focus_lost();
    for _ in 0..8 {
        r.block(1024);
    }
    assert_eq!(r.block(1024), 0.0, "focus loss released the gate");
    r.session.key_down("v", NONE, false);
    r.block(1024);
    r.session.modifiers_changed(Modifiers { control: true, ..NONE });
    for _ in 0..8 {
        r.block(1024);
    }
    assert_eq!(r.block(1024), 0.0, "a modifier change released the gate");
}

#[test]
fn a_key_repeat_does_not_press_again() {
    let mut r = rig(false);
    r.session.key_down("z", NONE, false);
    r.session.key_down("z", NONE, false);
    r.session.key_down("z", NONE, true);
    r.block(256);
    let mut ev = Vec::new();
    r.session.live().poll(&mut ev);
    assert!(ev.is_empty(), "one press, one voice, already reported by poll");
}

#[test]
fn with_the_session_transport_play_and_stop_are_requests_and_the_display_follows_it() {
    let mut r = rig(false);
    r.session.set_external_transport(true);
    r.session.key_down("space", NONE, false);
    assert!(!r.session.is_playing(), "the engine is not started here");
    assert_eq!(r.session.take_transport_request(), Some(true));
    assert_eq!(r.session.take_transport_request(), None);
    r.session.toggle_arm();
    r.session.show_playing(true);
    assert!(r.session.is_playing());
    assert_eq!(r.session.rec_state(), RecState::Recording, "starting from the top while armed records, as Play does");
    r.session.stop();
    assert_eq!(r.session.take_transport_request(), Some(false));
    assert!(r.session.is_playing(), "still rolling until the session stops");
    r.session.show_playing(false);
    assert!(!r.session.is_playing());
    assert_eq!(r.session.rec_state(), RecState::Armed, "the pass ended with the session");
    r.session.set_external_transport(false);
    r.session.toggle_play();
    assert!(r.session.is_playing(), "back to local play");
    assert_eq!(r.session.take_transport_request(), None);
}

#[test]
fn space_toggles_the_loop_and_escape_is_panic() {
    let mut r = rig(false);
    assert!(!r.session.is_playing());
    r.session.key_down("space", NONE, false);
    assert!(r.session.is_playing());
    assert!(r.block(4096) > 0.0, "the loop plays");
    r.session.key_down("space", NONE, true);
    assert!(r.session.is_playing(), "a repeat of space does not toggle again");
    r.session.key_down("escape", NONE, false);
    assert_eq!(r.block(64), 0.0, "panic silences everything");
    r.session.key_down("space", NONE, false);
    assert!(!r.session.is_playing());
    r.session.stop();
    assert!(!r.session.is_playing());
}

#[test]
fn the_probe_measures_press_to_block_times() {
    let mut r = rig(true);
    for _ in 0..5 {
        r.tap("z");
        r.block(256);
        r.block(256);
    }
    let ms = r.session.take_latency_ms();
    assert!(!ms.is_empty(), "samples were taken");
    assert!(ms.iter().all(|m| *m >= 0.0 && *m < 1000.0), "{ms:?}");
    assert!(r.session.take_latency_ms().is_empty(), "taken once");
}

// ---- recording ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_recorded_pass_snaps_the_press_keeps_the_raw_tick_and_builds_on_the_loop() {
    let mut r = rig_with(false, true);
    assert_eq!(r.session.rec_state(), RecState::Off);
    r.session.toggle_arm();
    assert_eq!(r.session.rec_state(), RecState::Armed);
    r.session.toggle_play();
    assert_eq!(r.session.rec_state(), RecState::Recording, "play from the start while armed records that bar");
    r.run(29_000 + 1000); // the last block started at frame 29000
    r.tap("a"); // pad 5, Clap: the loop has no hits on it
    assert_eq!(r.session.project().passes.len(), 0, "nothing is a pass until the trip ends");
    r.run(LOOP_FRAMES - 30_000 + 2_000);
    let p = r.session.project();
    assert_eq!(p.passes.len(), 1);
    assert_eq!(r.session.view(), View::Pass, "the new pass plays now");
    let pass = &p.passes[0];
    let clap = pass.hits.iter().find(|h| h.key == KeyId(4)).expect("the clap was recorded");
    assert_eq!(clap.raw_at, Some(967), "29000 frames of 115200 in 3840 ticks");
    assert_eq!(clap.at, 960, "snapped to the 1/16 grid");
    assert_eq!(pass.hits.len(), 15, "the loop's 14 hits and the new one");
    assert_eq!(pass.beats(), 4);
    assert_eq!(r.session.rec_state(), RecState::Recording, "still armed: the next pass has begun");
    assert!(r.session.message().unwrap().contains("Recorded pass 1"));
}

#[test]
fn a_second_pass_builds_on_the_first_and_an_empty_trip_makes_none() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("a");
    r.run(LOOP_FRAMES - 10_000 + 2_000); // wrapped: pass 1 exists, pass 2 is recording
    assert_eq!(r.session.project().passes.len(), 1);
    r.run(10_000);
    r.tap("s"); // pad 6, Tom
    r.run(LOOP_FRAMES + 2_000);
    let p = r.session.project();
    assert_eq!(p.passes.len(), 2);
    let second = &p.passes[1];
    assert!(second.hits.iter().any(|h| h.key == KeyId(4)), "the first pass's clap is in the second");
    assert!(second.hits.iter().any(|h| h.key == KeyId(5)), "and the new tom");
    assert_eq!(second.hits.len(), 16);
    // Disarm, then a whole trip with no presses: the pass in progress ends at the loop's end and is dropped.
    r.session.toggle_arm();
    assert_eq!(r.session.rec_state(), RecState::Finishing);
    r.run(LOOP_FRAMES + 2_000);
    assert_eq!(r.session.rec_state(), RecState::Off);
    assert_eq!(r.session.project().passes.len(), 2, "an empty trip is not a pass");
    assert_eq!(r.session.project().timeline.passes.len(), 2);
}

#[test]
fn stop_ends_a_recording_and_keeps_what_was_played() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.session.stop();
    assert_eq!(r.session.project().passes.len(), 1);
    assert!(!r.session.is_playing());
    assert_eq!(r.session.rec_state(), RecState::Armed, "still armed for the next play");
    r.session.toggle_play();
    assert_eq!(r.session.rec_state(), RecState::Recording, "from the start again");
}

#[test]
fn presses_when_not_recording_record_nothing() {
    let mut r = rig_with(false, true);
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    assert!(r.session.project().passes.is_empty());
}

#[test]
fn a_gate_pad_records_its_held_length() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(20_000);
    r.session.key_down("v", NONE, false);
    r.run(11_520); // 0.24 s: 384 ticks at 100 BPM
    r.session.key_up("v", NONE);
    r.run(LOOP_FRAMES + 2_000);
    let hit = r.session.project().passes[0].hits.iter().find(|h| h.key == KeyId(3) && h.raw_at.is_some()).copied().expect("the gate hit");
    let len = hit.length.expect("a gate hit has a length");
    assert!((380..=420).contains(&len), "length {len}: the test clock only moves by whole blocks");
}

#[test]
fn replace_clears_the_pressed_pads_own_hits() {
    let mut r = rig_with(false, true);
    r.session.toggle_record_mode();
    assert_eq!(r.session.settings().record.mode, RecordMode::Replace);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("z"); // the kick: the loop has four kicks
    r.run(LOOP_FRAMES + 2_000);
    let kicks = r.session.project().passes[0].hits.iter().filter(|h| h.key == KeyId(0)).count();
    assert_eq!(kicks, 1, "the loop's four kicks were replaced by the one played");
    assert!(r.session.project().passes[0].hits.iter().any(|h| h.key == KeyId(1)), "the snare is untouched");
}

#[test]
fn latency_compensation_moves_a_press_earlier() {
    let mut r = rig_with(false, true);
    r.session.set_latency_ms(100.0); // 4800 frames = 160 ticks
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(30_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    let clap = r.session.project().passes[0].hits.iter().find(|h| h.key == KeyId(4)).copied().unwrap();
    assert_eq!(clap.raw_at, Some(967 - 160));
}

#[test]
fn shortcuts_arm_and_undo_and_ask_for_dialogs() {
    let mut r = rig_with(false, true);
    assert_eq!(r.session.key_down("r", CTRL, false), None);
    assert!(r.session.is_armed());
    assert_eq!(r.session.key_down("s", CTRL, false), Some(Command::Save));
    assert_eq!(r.session.key_down("s", Modifiers { shift: true, ..CTRL }, false), Some(Command::SaveAs));
    assert_eq!(r.session.key_down("o", Modifiers { shift: true, ..CTRL }, false), Some(Command::OpenFolder));
    assert_eq!(r.session.key_down("e", Modifiers { shift: true, ..CTRL }, false), Some(Command::SaveBundle));
    assert_eq!(r.session.key_down("o", CTRL, false), Some(Command::Open));
    assert_eq!(r.session.key_down("e", CTRL, false), Some(Command::Export));
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    assert_eq!(r.session.project().passes.len(), 1);
    r.session.key_down("z", CTRL, false);
    assert_eq!(r.session.project().passes.len(), 0, "ctrl+z undoes the newest pass");
    assert_eq!(r.session.view(), View::Loop);
    assert!(!r.session.undo_pass(), "nothing left to undo");
    // A shortcut never plays the pad.
    assert_eq!(r.session.key_down("z", CTRL, false), None);
    assert!(!r.session.is_lit(0));
}

#[test]
fn the_song_view_plays_the_timeline_and_muting_a_pass_silences_it() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    for _ in 0..2 {
        r.run(10_000);
        r.tap("a");
        r.run(LOOP_FRAMES - 10_000 + 2_000);
    }
    r.session.toggle_arm();
    assert_eq!(r.session.project().passes.len(), 2);
    r.session.set_view(View::Song).unwrap();
    assert_eq!(r.session.play_beats(), 8.0, "two passes of four beats");
    let blocks = r.session.timeline_blocks();
    assert_eq!(blocks.iter().map(|b| (b.start, b.beats)).collect::<Vec<_>>(), vec![(0.0, 4.0), (4.0, 4.0)]);
    let id = blocks[1].id;
    assert!(r.session.toggle_pass_muted(id));
    assert!(r.session.timeline_blocks()[1].muted);
    assert!(r.session.toggle_pass_muted(id));
    assert!(!r.session.timeline_blocks()[1].muted);
    r.session.set_view(View::Loop).unwrap();
    assert_eq!(r.session.play_beats(), 4.0);
    assert!(r.session.delete_pass(id));
    assert_eq!(r.session.timeline_blocks().len(), 1);
}

#[test]
fn snap_settings_and_requantising_the_newest_pass() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(30_000);
    r.tap("a");
    r.run(LOOP_FRAMES - 30_000 + 2_000);
    r.session.toggle_arm();
    r.session.set_grid(Grid::Quarter);
    assert!(r.session.requantize_last_pass());
    let clap = r.session.project().passes[0].hits.iter().find(|h| h.key == KeyId(4)).copied().unwrap();
    assert_eq!(clap.at, 960, "967 is nearest to the beat");
    r.session.set_snap(false);
    r.session.requantize_last_pass();
    let clap = r.session.project().passes[0].hits.iter().find(|h| h.key == KeyId(4)).copied().unwrap();
    assert_eq!(clap.at, 967, "snap off gives the raw tick back");
    assert!(r.session.commit_last_pass());
    let clap = r.session.project().passes[0].hits.iter().find(|h| h.key == KeyId(4)).copied().unwrap();
    assert_eq!(clap.raw_at, None);
}

// ---- editing ------------------------------------------------------------------------------------------------------------------

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("dm-session-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn tempo_changes_the_loop_and_the_arrows_nudge_it() {
    let mut r = rig(false);
    let before = r.session.live().loop_size().0;
    r.session.key_down("up", NONE, false);
    assert_eq!(r.session.bpm(), 101.0);
    assert!(r.session.live().loop_size().0 < before, "a faster tempo is a shorter loop");
    r.session.key_down("down", NONE, false);
    r.session.key_down("down", NONE, false);
    assert_eq!(r.session.bpm(), 99.0);
    assert!(r.session.set_bpm(5.0).is_err());
    assert_eq!(r.session.bpm(), 99.0, "a refused tempo changes nothing");
    assert!(r.session.message().is_some());
    r.session.set_bpm(400.0).unwrap();
    r.session.nudge_bpm(1).unwrap();
    assert_eq!(r.session.bpm(), 400.0, "the tempo stops at its limit");
}

#[test]
fn a_tempo_change_while_recording_discards_the_recording() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.session.set_bpm(120.0).unwrap();
    assert_eq!(r.session.rec_state(), RecState::Off);
    r.run(LOOP_FRAMES + 2_000);
    assert!(r.session.project().passes.is_empty());
}

#[test]
fn steps_toggle_and_change_what_the_loop_plays() {
    let mut r = rig(false);
    r.session.toggle_play();
    assert!(r.session.step_is_on(0, 0));
    assert!(r.session.toggle_step(0, 0).is_ok());
    assert!(!r.session.step_is_on(0, 0));
    assert!(r.session.toggle_step(0, 99).is_err());
    assert!(r.session.toggle_step(99, 0).is_err());
    assert!(r.session.is_dirty());
    assert!(r.block(2048) >= 0.0);
}

#[test]
fn a_sound_is_loaded_from_a_wav_file_and_a_bad_file_changes_nothing() {
    let dir = temp_dir("load");
    let mut r = rig(false);
    let before = r.session.project().clone();
    let bad = dir.join("bad.wav");
    std::fs::write(&bad, b"nope").unwrap();
    assert!(r.session.load_sound_file(5, &bad).is_err());
    assert!(r.session.load_sound_file(5, &dir.join("missing.wav")).is_err());
    assert_eq!(r.session.project(), &before);
    // A WAV from a pad's own export is a real WAV.
    let wav = dir.join("kick-export.wav");
    r.session.export_pad(0, &wav).unwrap();
    r.session.load_sound_file(5, &wav).unwrap();
    assert_eq!(r.session.pad_label(5), "Tom", "a named pad keeps its name");
    assert!(r.session.message().unwrap().contains("kick-export"));
    r.session.rename_pad(5, "Kick 2").unwrap();
    assert_eq!(r.session.pad_label(5), "Kick 2");
    assert!(r.session.peaks(5, 16).iter().any(|p| *p > 0.1));
    assert!(r.session.peaks(99, 16).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn plugins_are_added_tuned_bypassed_moved_and_removed_and_change_the_export() {
    let dir = temp_dir("chain");
    let mut r = rig(false);
    let plain = dir.join("plain.wav");
    r.session.export_pad(0, &plain).unwrap();
    assert_eq!(r.session.add_plugin(0, "weirdnet.gain").unwrap(), 0);
    assert!(r.session.add_plugin(0, "nope").is_err());
    let Param::Float(db) = r.session.nudge_param(0, 0, "gain_db", -1).unwrap() else { panic!() };
    assert!(db < 0.0);
    let quiet = dir.join("quiet.wav");
    r.session.export_pad(0, &quiet).unwrap();
    let peak = |p: &std::path::Path| weirdnet_media::waveform::Waveform::from_wav(&std::fs::read(p).unwrap()).unwrap().peak();
    assert!(peak(&quiet) < peak(&plain), "the plugin changed the sound that is exported");
    assert!(r.session.toggle_bypass(0, 0).unwrap());
    let bypassed = dir.join("bypassed.wav");
    r.session.export_pad(0, &bypassed).unwrap();
    assert!((peak(&bypassed) - peak(&plain)).abs() < 1e-3, "a bypassed plugin does nothing");
    r.session.add_plugin(0, "weirdnet.levels").unwrap();
    r.session.move_plugin(0, 0, 1).unwrap();
    assert_eq!(r.session.project().keys[0].chain[1].plugin, "weirdnet.gain");
    r.session.remove_plugin(0, 0).unwrap();
    assert_eq!(r.session.project().keys[0].chain.len(), 1);
    assert!(r.session.remove_plugin(0, 9).is_err());
    assert_eq!(r.session.params_of(0, 0).unwrap().iter().filter(|p| p.name == "gain_db").count(), 1);
    r.session.toggle_gate(0).unwrap();
    assert!(r.session.pad_is_gate(0));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_project_saves_to_a_folder_and_opens_again_with_its_passes() {
    let dir = temp_dir("save");
    let target = dir.join("beat");
    let mut r = rig_with(false, true);
    assert!(r.session.save().is_err(), "no folder yet");
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    r.session.toggle_arm();
    assert!(r.session.is_dirty());
    r.session.save_as(&target).unwrap();
    assert!(!r.session.is_dirty());
    assert_eq!(r.session.folder(), Some(target.as_path()));
    assert!(target.join("project.json").exists());
    r.session.save().unwrap();
    // A fresh session opens it.
    let mut other = rig(false);
    other.session.open(&target).unwrap();
    assert_eq!(other.session.project().passes.len(), 1);
    assert_eq!(other.session.project().passes[0].hits, r.session.project().passes[0].hits);
    assert_eq!(other.session.view(), View::Loop);
    assert!(!other.session.is_dirty());
    assert!(other.session.pad_has_sound(0), "the audio came with it");
    // A folder that is not a project is refused and the open project stays.
    let before = other.session.project().clone();
    assert!(other.session.open(&dir).is_err());
    assert_eq!(other.session.project(), &before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_project_file_opens_whole_into_the_app_folder_and_a_bad_one_changes_nothing() {
    let dir = temp_dir("bundle");
    let home = dir.join("project");
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(5_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    r.session.toggle_arm();
    r.session.nudge_bpm(7).unwrap();
    let bytes = r.session.bundle().unwrap();
    // A phone with its own project already in the app folder opens the file over it.
    let mut other = rig(false);
    other.session.save_as(&home).unwrap();
    other.session.nudge_bpm(-3).unwrap();
    other.session.open_bundle(&bytes, &home, "beat.songnotes").unwrap();
    assert_eq!(other.session.project(), r.session.project());
    assert_eq!(other.session.folder(), Some(home.as_path()));
    assert!(!other.session.is_dirty());
    assert!(other.session.pad_has_sound(0), "the audio came with it");
    assert_eq!(other.session.message(), Some("Opened beat.songnotes"));
    assert!(!home.with_extension("incoming").exists());
    assert_eq!(drummachine_core::file::load(&home).unwrap().0, *r.session.project());
    // Garbage is refused and the open project and its folder stay.
    let before = other.session.project().clone();
    assert!(other.session.open_bundle(b"not a project", &home, "junk").is_err());
    assert_eq!(other.session.project(), &before);
    assert_eq!(drummachine_core::file::load(&home).unwrap().0, before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_mix_exports_as_a_wav_the_loop_before_any_pass_and_the_song_after() {
    let dir = temp_dir("export");
    let mut r = rig_with(false, true);
    let loop_wav = dir.join("loop.wav");
    r.session.export_mix(&loop_wav).unwrap();
    let w = weirdnet_media::waveform::Waveform::from_wav(&std::fs::read(&loop_wav).unwrap()).unwrap();
    assert_eq!((w.sample_rate(), w.channels(), w.samples().len()), (48_000, 2, LOOP_FRAMES * 2), "one loop, folded so it repeats cleanly");
    assert!(w.peak() > 0.1 && w.peak() < 1.0);
    r.session.toggle_arm();
    r.session.toggle_play();
    for _ in 0..2 {
        r.run(5_000);
        r.tap("a");
        r.run(LOOP_FRAMES - 5_000 + 2_000);
    }
    r.session.toggle_arm();
    let song = dir.join("song.wav");
    r.session.export_mix(&song).unwrap();
    let s = weirdnet_media::waveform::Waveform::from_wav(&std::fs::read(&song).unwrap()).unwrap();
    assert!(s.samples().len() >= LOOP_FRAMES * 2 * 2, "two passes of four beats");
    assert!(r.session.export_pad(7, &dir.join("cowbell.wav")).is_ok());
    assert!(r.session.export_pad(99, &dir.join("x.wav")).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- pad keys -----------------------------------------------------------------------------------------------------------------

#[test]
fn rebinding_a_pad_to_a_free_key_works_and_is_saved_for_this_user() {
    let dir = temp_dir("keys");
    let path = dir.join("settings.json");
    let mut r = rig(false);
    r.session = r.session.with_settings(Settings::default(), Some(path.clone()), None);
    r.session.begin_learn(0);
    assert_eq!(r.session.learning(), Some(0));
    r.session.key_down("m", NONE, false);
    assert_eq!(r.session.learning(), None);
    assert_eq!(r.session.pad_key(0), Some("m"));
    r.session.key_down("m", NONE, false);
    assert!(r.session.is_lit(0), "the new key plays the pad");
    r.session.key_up("m", NONE);
    r.session.key_down("z", NONE, false);
    assert!(!r.session.is_lit(0), "the old key does not");
    let saved = Settings::load(&path).unwrap();
    assert_eq!(saved.project_keys.values().next().unwrap().get(&0).map(String::as_str), Some("m"));
    // A new session with those settings starts with the key.
    let again = rig(false).session.with_settings(saved, None, None);
    assert_eq!(again.pad_key(0), Some("m"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_key_another_pad_has_asks_swap_or_take() {
    let mut r = rig(false);
    r.session.begin_learn(0);
    r.session.key_down("x", NONE, false); // pad 1's key
    let c = r.session.conflict().cloned().expect("a conflict");
    assert_eq!((c.key.as_str(), c.pad, c.other), ("x", PadId(0), PadId(1)));
    assert_eq!(r.session.pad_key(0), Some("z"), "nothing changed yet");
    // Escape drops the question without a change.
    r.session.key_down("escape", NONE, false);
    assert!(r.session.conflict().is_none());
    assert_eq!(r.session.pad_key(0), Some("z"));
    r.session.begin_learn(0);
    r.session.key_down("x", NONE, false);
    r.session.resolve_conflict(true);
    assert_eq!((r.session.pad_key(0), r.session.pad_key(1)), (Some("x"), Some("z")), "swapped");
    r.session.begin_learn(2);
    r.session.key_down("x", NONE, false);
    r.session.resolve_conflict(false);
    assert_eq!(r.session.pad_key(2), Some("x"));
    assert_eq!(r.session.pad_key(0), None, "taking the key leaves the other pad without one");
}

#[test]
fn reserved_keys_are_refused_escape_cancels_and_modifiers_wait() {
    let mut r = rig(false);
    r.session.begin_learn(0);
    r.session.key_down("shift", NONE, false);
    assert_eq!(r.session.learning(), Some(0), "a modifier alone is not a key");
    r.session.key_down("tab", NONE, false);
    assert_eq!(r.session.learning(), Some(0), "a reserved key is refused and learning goes on");
    assert!(r.session.message().unwrap().contains("reserved"));
    assert_eq!(r.session.key_down("escape", NONE, false), None);
    assert_eq!(r.session.learning(), None);
    assert_eq!(r.session.pad_key(0), Some("z"));
    r.session.key_down("z", NONE, false);
    assert!(r.session.is_lit(0), "keys play pads again after learning ends");
}

#[test]
fn pad_count_changes_rebuild_the_keys() {
    let mut r = rig(false);
    r.session.set_pad_count(12).unwrap();
    assert_eq!(r.session.pad_count(), 12);
    assert_eq!(r.session.pad_key(11), Some("r"));
    r.session.set_pad_count(4).unwrap();
    assert_eq!(r.session.pad_key(4), None);
    r.session.set_pad_count(0).unwrap();
    assert_eq!(r.session.pad_count(), 0);
    r.session.set_pad_count(4).unwrap();
    assert_eq!(r.session.pad_count(), 4);
    assert!(r.session.project().passes.is_empty());
    let _ = Hit::new(KeyId(0), 0);
}

#[test]
fn follow_tempo_toggles_per_pad_and_a_tempo_change_stretches_in_the_background() {
    let mut r = rig(false);
    assert!(!r.session.pad_follows(0));
    r.session.toggle_follow(0).unwrap();
    assert!(r.session.pad_follows(0));
    assert!(r.session.message().unwrap().contains("follows the tempo from 100"));
    assert_eq!(r.session.stretching(), 0, "no stretch at the tempo the sound was made at");
    r.session.set_bpm(80.0).unwrap();
    assert_eq!(r.session.stretching(), 1, "the stretch is queued and the call returned");
    let start = std::time::Instant::now();
    let mut swapped = false;
    while start.elapsed() < std::time::Duration::from_secs(20) {
        if r.session.poll() && r.session.stretching() == 0 {
            swapped = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(swapped, "the stretched sound arrived and the scene was rebuilt");
    r.session.toggle_follow(0).unwrap();
    assert!(!r.session.pad_follows(0));
    assert!(r.session.toggle_follow(7).is_err() || r.session.pad_count() > 7);
}

#[test]
fn the_pitch_and_duration_plugins_are_offered_and_change_the_exported_sound() {
    let dir = temp_dir("pitch");
    let mut r = rig(false);
    let ids: Vec<&str> = r.session.registry().ids().collect();
    assert!(ids.contains(&"weirdnet.pitch") && ids.contains(&"weirdnet.duration"));
    let frames = |p: &std::path::Path| weirdnet_media::waveform::Waveform::from_wav(&std::fs::read(p).unwrap()).unwrap().frames();
    let plain = dir.join("plain.wav");
    r.session.export_pad(0, &plain).unwrap();
    // Pitch up an octave with the length kept: the same number of frames.
    r.session.add_plugin(0, "weirdnet.pitch").unwrap();
    let Param::Float(st) = r.session.nudge_param(0, 0, "semitones", 1).unwrap() else { panic!() };
    assert!(st > 0.0);
    let shifted = dir.join("shifted.wav");
    r.session.export_pad(0, &shifted).unwrap();
    assert_eq!(frames(&shifted), frames(&plain), "preserve_length keeps the length");
    // Duration: a ratio above 1 makes it longer.
    r.session.add_plugin(0, "weirdnet.duration").unwrap();
    r.session.nudge_param(0, 1, "ratio", 1).unwrap();
    let long = dir.join("long.wav");
    r.session.export_pad(0, &long).unwrap();
    assert!(frames(&long) > frames(&plain), "a ratio above 1 lengthens the sound");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Stands in for ffmpeg: records the output format flag it was asked for and returns a marker.
struct StubFfmpeg(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl weirdnet_media::ffmpeg::Exec for StubFfmpeg {
    fn exec(&self, job: &weirdnet_media::ffmpeg::Job) -> weirdnet_media::Result<Vec<u8>> {
        let args = job.args.join(" ");
        self.0.lock().unwrap().push(args);
        Ok(b"STUB-AUDIO".to_vec())
    }
}

#[test]
fn exports_pick_their_format_from_the_file_name_and_the_chip_cycles_the_suggested_name() {
    let dir = temp_dir("formats");
    let mut r = rig(false);
    let calls = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    r.session.set_ffmpeg(Box::new(StubFfmpeg(calls.clone())));
    assert_eq!(r.session.export_format(), ExportFormat::Wav);
    for (name, flag) in [("mix.flac", "flac"), ("mix.mp3", "libmp3lame"), ("mix.opus", "libopus")] {
        let p = dir.join(name);
        r.session.export_mix(&p).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"STUB-AUDIO", "{name} came from the encoder");
        assert!(calls.lock().unwrap().last().unwrap().contains(flag), "{name} asked for {flag}: {:?}", calls.lock().unwrap());
    }
    r.session.export_pad(0, &dir.join("kick.mp3")).unwrap();
    assert_eq!(calls.lock().unwrap().len(), 4);
    // WAV and unknown extensions never touch ffmpeg.
    r.session.export_mix(&dir.join("plain.wav")).unwrap();
    r.session.export_mix(&dir.join("noext")).unwrap();
    assert_eq!(calls.lock().unwrap().len(), 4);
    assert_eq!(&std::fs::read(dir.join("noext")).unwrap()[..4], b"RIFF");
    // The chip walks WAV, FLAC, MP3, Opus.
    let mut seen = vec![];
    for _ in 0..4 {
        r.session.cycle_export_format();
        seen.push(r.session.export_format());
    }
    assert_eq!(seen, [ExportFormat::Flac, ExportFormat::Mp3, ExportFormat::Opus, ExportFormat::Wav]);
    assert!(r.session.message().unwrap().contains("WAV"));
}

#[test]
fn a_missing_ffmpeg_is_a_clear_message_and_writes_no_file() {
    let dir = temp_dir("noffmpeg");
    let mut r = rig(false);
    r.session.ffmpeg = None;
    r.session.ffmpeg_looked = true;
    let p = dir.join("mix.mp3");
    assert!(r.session.export_mix(&p).is_err());
    let m = r.session.message().unwrap().to_string();
    assert!(m.contains("DRUMMACHINE_FFMPEG") && m.contains("WAV works"), "{m}");
    assert!(!p.exists());
    r.session.export_mix(&dir.join("mix.wav")).unwrap();
}

#[test]
fn a_real_ffmpeg_writes_a_flac_of_a_pad() {
    let Ok(real) = weirdnet_media::ffmpeg::Runner::locate(Some("DRUMMACHINE_FFMPEG")) else {
        assert!(std::env::var_os("DRUMMACHINE_REQUIRE_FFMPEG").is_none(), "ffmpeg is required here");
        return;
    };
    let dir = temp_dir("realflac");
    let mut r = rig(false);
    r.session.set_ffmpeg(Box::new(real));
    let p = dir.join("kick.flac");
    r.session.export_pad(0, &p).unwrap();
    let b = std::fs::read(&p).unwrap();
    assert_eq!(&b[..4], b"fLaC");
    assert!(b.len() > 1_000);
}

#[test]
fn the_loop_strip_shows_every_pad_by_default_and_remembers_a_dragged_height() {
    let dir = temp_dir("stripheight");
    let file = dir.join("settings.json");
    let mut r = rig(false);
    r.session = r.session.with_settings(Settings::default(), Some(file.clone()), None);
    let all = r.session.loop_strip_height();
    assert_eq!(all, crate::layout::default_strip_height(r.session.pad_count()));
    assert!(all >= r.session.pad_count() as f32 * crate::layout::STRIP_ROW_PITCH - 2.0, "every row fits by default");
    // Dragging changes the height right away but the file is only written when the drag ends.
    r.session.set_loop_strip_height(200.0);
    assert_eq!(r.session.loop_strip_height(), 200.0);
    assert!(!file.exists());
    r.session.finish_loop_strip_resize();
    assert_eq!(Settings::load(&file).unwrap().loop_strip_height, Some(200.0));
    // Out-of-range drags are held to the limits.
    r.session.set_loop_strip_height(-50.0);
    assert_eq!(r.session.loop_strip_height(), crate::layout::STRIP_MIN);
    r.session.set_loop_strip_height(1e9);
    assert_eq!(r.session.loop_strip_height(), crate::layout::STRIP_MAX);
    // A new session reading the file starts at the saved height, and a reset goes back to showing every row.
    r.session.set_loop_strip_height(150.0);
    r.session.finish_loop_strip_resize();
    let mut again = rig(false);
    again.session = again.session.with_settings(Settings::load(&file).unwrap(), Some(file.clone()), None);
    assert_eq!(again.session.loop_strip_height(), 150.0);
    again.session.reset_loop_strip_height();
    assert_eq!(again.session.loop_strip_height(), all);
    assert_eq!(Settings::load(&file).unwrap().loop_strip_height, None);
}

#[test]
fn an_old_settings_file_without_a_strip_height_still_loads() {
    let s = Settings::from_json(r#"{"version":1}"#).unwrap();
    assert_eq!(s.loop_strip_height, None);
    assert!(!s.to_json().unwrap().contains("loop_strip_height"));
}

fn type_keys(r: &mut Rig, keys: &[&str]) {
    for k in keys {
        r.session.key_down(k, NONE, false);
        r.session.key_up(k, NONE);
    }
}

#[test]
fn a_typed_tempo_applies_on_enter_and_escape_cancels() {
    let mut r = rig(false);
    let before = r.session.bpm();
    r.session.begin_bpm_edit();
    assert_eq!(r.session.bpm_editing(), Some(before.to_string().as_str()));
    // Backspace clears the old number, then digits type.
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", "9", "6"]);
    assert_eq!(r.session.bpm_editing(), Some("96"));
    assert_eq!(r.session.bpm(), before, "nothing changes while typing");
    type_keys(&mut r, &["enter"]);
    assert_eq!((r.session.bpm_editing(), r.session.bpm()), (None, 96.0));
    // A decimal is kept; a second point and letters are ignored.
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "9", "2", ".", ".", "5", "x"]);
    assert_eq!(r.session.bpm_editing(), Some("92.5"));
    type_keys(&mut r, &["enter"]);
    assert_eq!(r.session.bpm(), 92.5);
    // Escape leaves the tempo alone.
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", "1", "5", "0"]);
    type_keys(&mut r, &["escape"]);
    assert_eq!((r.session.bpm_editing(), r.session.bpm()), (None, 92.5));
    assert!(r.session.message().unwrap().contains("unchanged"));
}

#[test]
fn a_typed_tempo_outside_the_range_is_limited_and_bad_text_is_refused() {
    let mut r = rig(false);
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", "9", "9", "9", "enter"]);
    assert_eq!(r.session.bpm(), 400.0);
    assert!(r.session.message().unwrap().contains("limited to 400"), "{:?}", r.session.message());
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", "3", "enter"]);
    assert_eq!(r.session.bpm(), 20.0);
    // A lone point is not a number: refused with a message, and the field stays open to fix it.
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", ".", "enter"]);
    assert!(r.session.bpm_editing().is_some());
    assert!(r.session.message().unwrap().contains("not a tempo"), "{:?}", r.session.message());
    type_keys(&mut r, &["backspace", "8", "0", "enter"]);
    assert_eq!((r.session.bpm_editing(), r.session.bpm()), (None, 80.0));
    // Empty means no change.
    r.session.begin_bpm_edit();
    type_keys(&mut r, &["backspace", "backspace", "backspace", "backspace", "enter"]);
    assert_eq!((r.session.bpm_editing(), r.session.bpm()), (None, 80.0));
}

#[test]
fn pad_keys_space_and_arrows_do_nothing_while_the_tempo_is_being_typed() {
    let mut r = rig(false);
    // A held pad stays held when typing starts (so it can be heard while a value is typed) and goes with its key.
    r.session.key_down("z", NONE, false);
    assert!(r.session.is_lit(0));
    r.session.begin_bpm_edit();
    assert!(r.session.is_lit(0), "a held pad stays held");
    let bpm = r.session.bpm();
    for k in ["z", "x", "c", "m", "space", "up", "down"] {
        r.session.key_down(k, NONE, false);
    }
    assert!(!(1..4).any(|i| r.session.is_lit(i)), "no other pad plays");
    r.session.key_up("z", NONE);
    assert!(!r.session.is_lit(0), "its key going up lets it go");
    assert!(!r.session.is_playing(), "space does not start playback");
    assert_eq!(r.session.bpm(), bpm, "the arrows do not nudge the tempo while typing");
    assert_eq!(r.session.bpm_editing().map(str::len), Some(bpm.to_string().len()), "and nothing typed into the field");
    // Back to normal afterwards: pads play and the arrows nudge.
    type_keys(&mut r, &["escape"]);
    r.session.key_down("z", NONE, false);
    assert!(r.session.is_lit(0));
    r.session.key_up("z", NONE);
    r.session.key_down("up", NONE, false);
    assert_eq!(r.session.bpm(), bpm + 1.0);
    let r2 = r.session.nudge_bpm(-1);
    assert!(r2.is_ok());
    assert_eq!(r.session.bpm(), bpm);
}

#[test]
fn typing_a_tempo_is_not_started_while_a_key_is_being_learned() {
    let mut r = rig(false);
    r.session.begin_learn(0);
    r.session.begin_bpm_edit();
    assert_eq!(r.session.bpm_editing(), None);
}

#[test]
fn several_fingers_hold_different_pads_and_each_lifts_alone() {
    let mut r = rig(false);
    r.session.touch_down(0);
    r.session.touch_down(1);
    r.session.touch_down(2);
    assert!(r.session.is_lit(0) && r.session.is_lit(1) && r.session.is_lit(2), "three fingers, three pads");
    // A second finger on a held pad changes nothing; lifting pad 1 leaves the others held.
    r.session.touch_down(1);
    r.session.touch_up(1);
    assert!(r.session.is_lit(0) && r.session.is_lit(2));
    r.session.touch_up(5);
    // Out of range is ignored.
    r.session.touch_down(99);
    // Every held finger is let go together when the app is backgrounded.
    r.session.release_touches();
    assert!(!(0..8).any(|i| r.session.is_lit(i)), "everything released");
}

#[test]
fn touches_sound_and_a_lost_focus_releases_them() {
    let mut r = rig(false);
    r.session.touch_down(0);
    let peak = r.block(2048);
    assert!(peak > 0.01, "a touched pad is heard, peak {peak}");
    r.session.focus_lost();
    assert!(r.session.touched.is_empty(), "no finger is held any more (a one-shot still rings out)");
}

#[test]
fn a_tempo_given_as_text_is_applied_limited_or_refused() {
    let mut r = rig(false);
    assert!(r.session.apply_bpm_text(" 96 "));
    assert_eq!(r.session.bpm(), 96.0);
    assert!(r.session.apply_bpm_text("92.5"));
    assert_eq!(r.session.bpm(), 92.5);
    assert!(r.session.apply_bpm_text("999"));
    assert_eq!(r.session.bpm(), 400.0);
    for bad in ["", "abc", ".", "1e3", "-5", "12345678"] {
        assert!(!r.session.apply_bpm_text(bad), "{bad:?}");
        assert_eq!(r.session.bpm(), 400.0, "{bad:?} changes nothing");
        assert!(r.session.bpm_editing().is_none());
    }
}

fn rig_empty() -> Rig {
    let store = MemoryStore::new();
    let project = drummachine_core::Project::new("following");
    let config = SinkConfig::new(48_000, 2);
    let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
    live.set_project(&project, &store, &Registry::with_builtins()).unwrap();
    let mut sink = ManualSink::new();
    let running = sink.start(config, audio.into_render()).unwrap();
    Rig { session: Session::new(live, project, Box::new(store), false), sink, _running: running }
}

#[test]
fn a_follower_takes_the_hosts_project_and_sounds_and_cannot_edit() {
    let mut host = rig(false);
    let mut member = rig_empty();
    member.session.set_read_only(Some("following the host".into()));
    host.session.toggle_step(0, 3).unwrap();
    let p = host.session.project().clone();

    // the sounds come first; without them the project is refused
    let missing = member.session.missing_sounds(&p);
    assert!(!missing.is_empty());
    assert!(member.session.follow(p.clone()).is_err());
    for r in &missing {
        let bytes = host.session.sound(r).unwrap();
        assert_eq!(member.session.put_sound(&bytes).unwrap(), *r);
    }
    assert!(member.session.missing_sounds(&p).is_empty());
    member.session.follow(p).unwrap();
    assert_eq!(member.session.pad_count(), host.session.pad_count());
    assert!(member.session.step_is_on(0, 3));
    assert!(!member.session.is_dirty(), "following is not an edit of yours");

    // read-only: edits are refused and say why; the project stays the host's
    assert!(member.session.toggle_step(0, 5).is_err());
    assert_eq!(member.session.message(), Some("Read only: following the host"));
    assert!(member.session.set_bpm(150.0).is_err());
    member.session.toggle_arm();
    assert!(!member.session.is_armed(), "no recording while following");
    assert!(!member.session.undo_pass());
    assert!(!member.session.step_is_on(0, 5));
    assert_eq!(member.session.bpm(), host.session.bpm());

    // it still plays the host's loop, and a pad sounds
    member.session.toggle_play();
    let mut peak = 0.0f32;
    for _ in 0..30 {
        peak = peak.max(member.block(1000));
    }
    assert!(peak > 0.01, "the followed loop plays: {peak}");

    // the host's next change arrives the same way
    host.session.set_bpm(132.0).unwrap();
    member.session.follow(host.session.project().clone()).unwrap();
    assert_eq!(member.session.bpm(), 132.0);
    assert!(member.session.is_playing(), "playback keeps going");

    // back to editable
    member.session.set_read_only(None);
    member.session.toggle_step(0, 5).unwrap();
}

// ---- steps per bar, adding and removing pads, undo ----------------------------------------------------------------------------

#[test]
fn the_steps_per_bar_change_the_strip_and_the_snap_and_undo_takes_it_back() {
    let mut r = rig(false);
    let on: Vec<u32> = (0..16).filter(|s| r.session.step_is_on(0, *s)).collect();
    let m = r.session.set_resolution(Grid::ThirtySecond).unwrap();
    assert_eq!(m, drummachine_core::Resnapped::default(), "a finer grid moves nothing");
    assert_eq!(
        (r.session.project().loop_.steps(), r.session.resolution(), r.session.project().quantize.grid),
        (32, Some(Grid::ThirtySecond), Grid::ThirtySecond)
    );
    assert_eq!(r.session.message(), Some("1/32: 32 steps a bar"));
    for s in &on {
        assert!(r.session.step_is_on(0, s * 2), "step {s} is now step {}", s * 2);
    }
    assert!(r.session.toggle_step(0, 31).unwrap());
    assert!(r.session.undo());
    assert!(!r.session.step_is_on(0, 31));
    assert!(r.session.undo());
    assert_eq!((r.session.project().loop_.steps(), r.session.resolution()), (16, Some(Grid::Sixteenth)));
    assert_eq!(r.session.message(), Some("Undid the steps per bar change"));
    r.session.set_resolution(Grid::EighthTriplet).unwrap();
    assert_eq!(r.session.project().loop_.steps(), 12);
}

#[test]
fn a_press_recorded_at_thirty_two_steps_a_bar_snaps_to_that_grid() {
    let mut r = rig_with(false, true);
    r.session.set_resolution(Grid::ThirtySecond).unwrap();
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(32_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    let hit = r.session.project().passes[0].hits.iter().copied().find(|h| h.raw_at.is_some()).expect("the press");
    let raw = hit.raw_at.unwrap();
    assert_eq!(hit.at % 120, 0, "on the 1/32 grid: {hit:?}");
    assert!(hit.at.abs_diff(raw) <= 60, "the nearest 1/32 step: {hit:?}");
    assert_ne!(hit.at % 240, 0, "a step the 1/16 grid does not have (press at tick {raw})");
}

#[test]
fn sixty_four_steps_a_bar_show_on_the_strip_and_a_press_snaps_to_that_grid() {
    let mut r = rig_with(false, true);
    r.session.set_resolution(Grid::SixtyFourth).unwrap();
    assert_eq!(r.session.message(), Some("1/64: 64 steps a bar"));
    assert_eq!((r.session.strip_steps(), r.session.project().quantize.grid), (64, Grid::SixtyFourth));
    assert!(r.session.toggle_step(0, 63).unwrap(), "the last 1/64 of the bar");
    assert!(r.session.toggle_step(0, 63).is_ok());
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(32_000);
    r.tap("a");
    r.run(LOOP_FRAMES + 2_000);
    let hit = r.session.project().passes[0].hits.iter().copied().find(|h| h.raw_at.is_some()).expect("the press");
    let raw = hit.raw_at.unwrap();
    assert_eq!(hit.at % 60, 0, "on the 1/64 grid: {hit:?}");
    assert!(hit.at.abs_diff(raw) <= 30, "the nearest 1/64 step: {hit:?}");
}

#[test]
fn steps_dragged_over_the_header_save_as_a_shorter_loop_and_undo_takes_it_back() {
    let mut r = marked_bars(2);
    let bank = r.session.bank().len();
    // at 1/16: a beat is four steps, and a drag over whole beats is named by its beats
    assert!(r.session.pick_steps(20, 20));
    assert_eq!(r.session.step_section(), Some((20, 1)));
    assert_eq!(r.session.message(), Some("Bar 2 beat 2 \u{b7} 1/16 picked: save to the bank as a shorter loop"));
    assert!(r.session.pick_steps(27, 16), "a drag back from step 28 to step 17");
    assert_eq!(r.session.step_section(), Some((16, 12)));
    assert!(r.session.step_in_section(27) && !r.session.step_in_section(28));
    assert_eq!(r.session.message(), Some("Bar 2 beats 1\u{2013}3 (3 beats) picked: save to the bank as a shorter loop"));
    let id = r.session.save_step_section("").unwrap();
    assert_eq!(r.session.message(), Some("Saved bar 2 beats 1\u{2013}3 (3 beats) to the bank as \"Bar 2 beats 1\u{2013}3\""));
    assert_eq!(r.session.undo_label(), Some("saving the steps"));
    let saved = r.session.bank().iter().find(|s| s.id == id).unwrap().clone();
    assert_eq!(saved.length, 3 * 960);
    r.session.click_saved(id).unwrap();
    assert_eq!(r.session.project().loop_.beats(), 3, "it loads as a three-beat loop");
    assert!(r.session.undo() && r.session.undo());
    assert_eq!(r.session.bank().len(), bank);
    // picking bars takes the place of picked steps, and the other way round
    r.session.pick_steps(1, 2);
    r.session.pick_bar(0, false);
    assert_eq!((r.session.step_section(), r.session.bar_section()), (None, Some((0, 1))));
    r.session.pick_steps(1, 1);
    assert_eq!((r.session.step_section(), r.session.bar_section()), (Some((1, 1)), None));
    assert!(r.session.pick_steps(1, 1), "the picked step again lets go");
    assert_eq!(r.session.step_section(), None);
    assert!(!r.session.pick_steps(0, 32), "past the end");
    r.session.pick_steps(2, 3);
    r.session.clear_bar_section();
    assert_eq!(r.session.step_section(), None);
    assert!(r.session.save_step_section("").is_err(), "nothing picked");
    // a pick does not survive a change of grid: its steps would mean other ticks
    r.session.pick_steps(2, 3);
    r.session.set_resolution(Grid::ThirtySecond).unwrap();
    assert_eq!(r.session.step_section(), None);
}

#[test]
fn one_sixty_fourth_step_saves_and_loads_as_a_one_step_loop_that_still_takes_bar_picks_away() {
    let mut r = marked_bars(2);
    r.session.set_resolution(Grid::SixtyFourth).unwrap();
    // bar 2, beat 3, its third 1/64
    assert!(r.session.pick_steps(64 + 32 + 2, 64 + 32 + 2));
    assert_eq!(r.session.message(), Some("Bar 2 beat 3 step 3 \u{b7} 1/64 picked: save to the bank as a shorter loop"));
    let id = r.session.save_step_section("").unwrap();
    assert_eq!(r.session.message(), Some("Saved bar 2 beat 3 step 3 \u{b7} 1/64 to the bank as \"Bar 2 beat 3 step 3 \u{b7} 1/64\""));
    let saved = r.session.bank().iter().find(|s| s.id == id).unwrap().clone();
    assert_eq!((saved.length, saved.subdivision), (60, 16));
    r.session.click_saved(id).unwrap();
    assert_eq!((r.session.project().loop_.length, r.session.strip_steps(), r.session.strip_beats()), (60, 1, 1));
    // a loop that is not whole bars has no bar sections, but its steps still pick and save
    assert!(!r.session.pick_bar(0, false));
    assert!(r.session.pick_steps(0, 0));
    assert_eq!(r.session.step_section(), Some((0, 1)));
    // and + on Bars makes it the bar it reaches into: the step repeats through the bar
    r.session.nudge_bars(1).unwrap();
    assert_eq!(r.session.message(), Some("Loop: 1 bar (2.40 s at 100 BPM)"));
    assert_eq!((r.session.project().loop_.length, r.session.strip_steps()), (3840, 64));
}

#[test]
fn an_added_pad_gets_a_free_key_and_one_from_a_wav_gets_its_sound_and_name() {
    let dir = temp_dir("addpad");
    let mut r = rig(false);
    r.session = r.session.with_settings(Settings::default(), Some(dir.join("settings.json")), None);
    let before: Vec<Option<String>> = (0..8).map(|i| r.session.pad_key(i).map(str::to_string)).collect();
    assert_eq!(r.session.add_pad(None).unwrap(), 8);
    assert_eq!(r.session.pad_count(), 9);
    assert!(!r.session.pad_has_sound(8));
    let key = r.session.pad_key(8).expect("a key").to_string();
    assert!(!before.contains(&Some(key.clone())), "a key no other pad has: {key}");
    assert_eq!((0..8).map(|i| r.session.pad_key(i).map(str::to_string)).collect::<Vec<_>>(), before);
    r.session.key_down(&key, NONE, false);
    assert!(r.session.is_lit(8));
    r.session.key_up(&key, NONE);

    let sound = r.session.project().instruments[0].source;
    let wav = dir.join("Rimshot.wav");
    std::fs::write(&wav, r.session.sound(&sound).unwrap()).unwrap();
    assert_eq!(r.session.add_pad(Some(&wav)).unwrap(), 9);
    assert_eq!(r.session.pad_label(9), "Rimshot");
    assert!(r.session.pad_has_sound(9));
    assert_ne!(r.session.pad_key(9), Some(key.as_str()));
    assert!(r.session.add_pad(Some(&dir.join("missing.wav"))).is_err());
    assert_eq!(r.session.pad_count(), 10, "a failed add adds nothing");
    // the keys are kept with the project in the settings file
    let saved = Settings::load(&dir.join("settings.json")).unwrap();
    assert_eq!(saved.project_keys.values().next().unwrap().len(), 10);
    assert!(r.session.undo() && r.session.undo());
    assert_eq!(r.session.pad_count(), 8);
    // loading a sound into an existing pad still works
    r.session.load_sound_file(2, &wav).unwrap();
    assert_eq!(r.session.message(), Some("Loaded Rimshot on pad 3"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn removing_a_pad_takes_its_steps_and_hits_and_the_others_keep_their_keys_until_undo() {
    let mut r = rig_with(false, true);
    let keys: Vec<String> = (0..8).map(|i| r.session.pad_key(i).unwrap().to_string()).collect();
    let labels: Vec<String> = (0..8).map(|i| r.session.pad_label(i).to_string()).collect();
    // a pass with hits on pad 2 and pad 5
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(5_000);
    r.tap(&keys[1]);
    r.tap(&keys[4]);
    r.run(LOOP_FRAMES + 2_000);
    r.session.toggle_arm();
    r.session.toggle_play();
    let snare = r.session.key_at(1).unwrap();
    let steps = r.session.project().loop_.hits.iter().filter(|h| h.key == snare).count();
    assert!(steps > 0);
    let before = r.session.project().clone();

    let gone = r.session.remove_pad(1).unwrap();
    // the pass holds the loop's steps it played over (overdub) and the tap
    assert_eq!((gone.loop_hits, gone.pass_hits, gone.passes), (steps, steps + 1, 1));
    assert_eq!(r.session.pad_count(), 7);
    assert!(r.session.message().unwrap().starts_with(&format!("Removed pad 2 ({})", labels[1])));
    let clap = r.session.key_at(3).unwrap();
    assert!(r.session.project().passes[0].hits.iter().any(|h| h.key == clap && h.raw_at.is_some()), "the other pad's hit stays");
    assert!(r.session.project().passes[0].hits.iter().all(|h| h.key != snare));
    for i in 1..7 {
        assert_eq!(r.session.pad_label(i), labels[i + 1]);
        assert_eq!(r.session.pad_key(i), Some(keys[i + 1].as_str()), "pad {} keeps its key", labels[i + 1]);
    }
    r.session.key_down(&keys[1], NONE, false);
    assert!((0..7).all(|i| !r.session.is_lit(i)), "the removed pad's key plays nothing");
    r.session.key_up(&keys[1], NONE);

    assert!(r.session.undo());
    assert_eq!(r.session.project(), &before);
    assert_eq!((0..8).map(|i| r.session.pad_key(i).unwrap().to_string()).collect::<Vec<_>>(), keys);
    while r.session.pad_count() > 0 {
        r.session.remove_pad(0).unwrap();
    }
    assert_eq!(r.session.pad_count(), 0);
    r.session.project().validate().unwrap();
}

#[test]
fn undo_covers_steps_sounds_passes_and_snap_but_not_a_rebind_and_merges_nudges() {
    let mut r = rig(false);
    assert!(!r.session.undo());
    assert_eq!(r.session.message(), Some("Nothing to undo"));
    let bpm = r.session.bpm();
    for _ in 0..5 {
        r.session.nudge_bpm(1).unwrap();
    }
    assert_eq!(r.session.undo_depth(), 1, "quick nudges are one change");
    assert!(r.session.undo());
    assert_eq!(r.session.bpm(), bpm);
    let snap = r.session.project().quantize.enabled;
    r.session.set_snap(!snap);
    r.session.toggle_step(0, 1).unwrap();
    r.session.begin_learn(0);
    r.session.key_down("m", NONE, false);
    assert_eq!(r.session.undo_label(), Some("the step"));
    assert!(r.session.undo());
    assert_eq!(r.session.pad_key(0), Some("m"), "the rebind stays");
    assert!(r.session.undo());
    assert_eq!(r.session.project().quantize.enabled, snap);
    for i in 0..(MAX_UNDO + 5) {
        r.session.toggle_step(1, (i % 16) as u32).unwrap();
    }
    assert_eq!(r.session.undo_depth(), MAX_UNDO);
}

#[test]
fn a_follower_takes_pads_added_or_removed_and_the_steps_per_bar() {
    let mut host = rig(false);
    let mut member = rig_empty();
    member.session.set_read_only(Some("following the host".into()));
    host.session.set_resolution(Grid::ThirtySecond).unwrap();
    host.session.remove_pad(3).unwrap();
    host.session.add_pad(None).unwrap();
    host.session.toggle_step(7, 31).unwrap();
    let p = host.session.project().clone();
    for s in member.session.missing_sounds(&p) {
        member.session.put_sound(&host.session.sound(&s).unwrap()).unwrap();
    }
    member.session.follow(p).unwrap();
    assert_eq!((member.session.pad_count(), member.session.project().loop_.steps()), (8, 32));
    assert!(member.session.step_is_on(7, 31));
    assert!(member.session.remove_pad(0).is_err() && member.session.add_pad(None).is_err() && member.session.set_resolution(Grid::Eighth).is_err());
    assert!(!member.session.undo(), "a follower has nothing to undo");
}

// ---- loop length in bars (A) --------------------------------------------------------------------------------------------------

fn seconds_of(path: &std::path::Path) -> f64 {
    let w = weirdnet_media::waveform::Waveform::from_wav(&std::fs::read(path).unwrap()).unwrap();
    w.samples().len() as f64 / f64::from(w.channels()) / f64::from(w.sample_rate())
}

#[test]
fn bars_are_typed_or_nudged_held_to_the_range_and_a_longer_loop_repeats_the_pattern() {
    let mut r = rig(false);
    assert_eq!(r.session.bars(), 1);
    let one = r.session.project().loop_.hits.len();
    r.session.begin_typing(Field::Bars);
    assert_eq!(r.session.typed(Field::Bars), Some("1"));
    r.session.key_down("backspace", NONE, false);
    r.session.key_down("2", NONE, false);
    r.session.key_down("a", NONE, false); // a pad key types nothing and plays nothing
    assert_eq!(r.session.typed(Field::Bars), Some("2"));
    r.session.key_down("enter", NONE, false);
    assert_eq!(r.session.typing(), None);
    assert_eq!((r.session.bars(), r.session.project().loop_.beats()), (2, 8));
    assert_eq!(r.session.project().loop_.hits.len(), 2 * one, "the pattern repeats into the new bar");
    assert_eq!(r.session.live().loop_size().0, 2 * LOOP_FRAMES as u64, "what plays is two bars");
    assert!(r.session.message().unwrap().contains("2 bars (4.80 s at 100 BPM)"), "{:?}", r.session.message());
    assert!(r.session.nudge_bars(1).is_ok());
    assert_eq!(r.session.bars(), 3);
    assert!(!r.session.apply_typed(Field::Bars, "2.5"), "whole bars only");
    assert!(r.session.apply_typed(Field::Bars, "40"));
    assert_eq!(r.session.bars(), 16);
    assert!(r.session.message().unwrap().contains("limited to 16 bars"));
    assert!(r.session.apply_typed(Field::Bars, "0"));
    assert_eq!(r.session.bars(), 1);
    assert_eq!(r.session.project().loop_.hits.len(), one, "back to one bar: the steps past it are cut");
    r.session.undo();
    assert_eq!(r.session.bars(), 16, "undo brings the length back");
    // the tempo field still works through the general one
    r.session.begin_bpm_edit();
    r.session.key_down("escape", NONE, false);
    assert_eq!(r.session.message(), Some("Tempo unchanged"));
}

#[test]
fn a_two_bar_loop_at_160_bpm_records_two_bar_passes_and_the_song_export_has_every_trip() {
    // m3talsmith's case, with the loop set to two bars: each trip is 3 s and becomes one pass; the song export covers them all.
    let dir = temp_dir("bars");
    let mut r = rig_with(false, true);
    r.session.set_bpm(160.0).unwrap();
    r.session.set_bars(2).unwrap();
    let lf = r.session.live().loop_size().0 as usize;
    assert_eq!(lf, 144_000, "two bars at 160 BPM are 3 s");
    r.session.toggle_arm();
    r.session.toggle_play();
    for _ in 0..3 {
        r.run(5_000);
        r.tap("a");
        r.run(lf / 2); // a press in the second bar too
        r.tap("s");
        r.run(lf - 5_000 - lf / 2 + 2_000);
    }
    r.session.toggle_arm();
    r.run(lf + 2_000);
    r.session.stop();
    let p = r.session.project();
    assert_eq!(p.passes.len(), 3);
    assert!(p.passes.iter().all(|x| x.beats() == 8), "every pass is two bars");
    assert!(p.passes[0].hits.iter().any(|h| h.key == KeyId(5) && h.at >= 3_840), "the press in the second bar was recorded there");
    let song = dir.join("song.wav");
    r.session.export_mix(&song).unwrap();
    let s = seconds_of(&song);
    assert!((9.0..9.6).contains(&s), "three two-bar trips at 160 BPM and the ring-out: {s} s");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn after_a_length_change_the_newest_pass_repeats_to_the_new_length_and_the_next_pass_builds_on_it() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("a");
    r.run(LOOP_FRAMES - 10_000 + 2_000);
    r.session.stop(); // one one-bar pass
    assert_eq!(r.session.project().passes.len(), 1);
    assert_eq!(r.session.view(), View::Pass);
    let first = r.session.project().passes[0].hits.len();
    r.session.set_bars(2).unwrap();
    assert_eq!(r.session.live().loop_size().0, 2 * LOOP_FRAMES as u64, "the newest pass plays over two bars");
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("s");
    r.run(2 * LOOP_FRAMES - 10_000 + 2_000);
    r.session.stop();
    let p = r.session.project();
    assert_eq!(p.passes.len(), 2);
    assert_eq!(p.passes[0].beats(), 4, "the first pass stays as it was played");
    assert_eq!(p.passes[1].beats(), 8);
    assert_eq!(p.passes[1].hits.len(), 2 * first + 1, "the first pass twice and the new tom");
    assert_eq!(p.timeline.passes[1].start, 3_840, "the second pass follows the first");
}

#[test]
fn a_plugin_number_is_typed_with_a_minus_and_held_to_its_range_and_choices_and_switches_are_set() {
    let mut r = rig(false);
    r.session.add_plugin(0, "weirdnet.levels").unwrap();
    let f = Field::Param { pad: 0, index: 0, name: "target_db" };
    r.session.begin_typing(f);
    assert_eq!(r.session.typed(f), Some("-1"), "the field opens on the current value");
    for k in ["backspace", "backspace", "-", "6", ".", "5", "x", "enter"] {
        r.session.key_down(k, NONE, false);
    }
    let value = |s: &Session, name: &str| s.params_of(0, 0).unwrap().into_iter().find(|p| p.name == name).unwrap().value;
    assert_eq!(value(&r.session, "target_db"), Param::Float(-6.5));
    assert_eq!(r.session.message(), Some("target_db -6.5 dBFS"));
    assert!(r.session.apply_typed(f, "12"));
    assert_eq!(value(&r.session, "target_db"), Param::Float(0.0));
    assert!(r.session.message().unwrap().contains("limited to 0 dBFS (allowed -60 to 0)"), "{:?}", r.session.message());
    assert!(!r.session.apply_typed(f, "--3"));
    assert!(!r.session.apply_typed(f, "abc"));
    assert!(r.session.message().unwrap().contains("a number from -60 to 0"));
    // a choice from its list, and a switch
    r.session.set_param(0, 0, "target", Param::Choice("rms".into())).unwrap();
    assert_eq!(value(&r.session, "target"), Param::Choice("rms".into()));
    assert!(r.session.set_param(0, 0, "target", Param::Choice("loud".into())).is_err(), "only a listed choice");
    r.session.add_plugin(0, "weirdnet.gain").unwrap();
    r.session.set_param(0, 1, "invert", Param::Bool(true)).unwrap();
    assert_eq!(r.session.params_of(0, 1).unwrap().into_iter().find(|p| p.name == "invert").unwrap().value, Param::Bool(true));
    // a switch or a choice is not typed
    r.session.begin_typing(Field::Param { pad: 0, index: 0, name: "target" });
    assert_eq!(r.session.typing(), None);
    // quick changes to one setting are one undo; another setting is its own
    let depth = r.session.undo_depth();
    for x in [-10.0, -20.0, -30.0] {
        r.session.set_param(0, 0, "target_db", Param::Float(x)).unwrap();
    }
    r.session.set_param(0, 0, "pan", Param::Float(0.5)).unwrap();
    assert_eq!(r.session.undo_depth(), depth + 2);
    r.session.undo();
    assert_eq!(r.session.message(), Some("Undid the pan setting change (pad 1, plugin 1)"));
    assert_eq!(value(&r.session, "target_db"), Param::Float(-30.0));
    r.session.undo();
    assert_eq!(value(&r.session, "target_db"), Param::Float(0.0), "the slide and the typed value before it merge only when quick");
}

#[test]
fn the_recording_delay_the_pad_count_and_a_pad_name_are_typed() {
    let mut r = rig(false);
    assert!(r.session.apply_typed(Field::Latency, "12.5"));
    assert_eq!(r.session.settings().record.latency_ms, 12.5);
    assert!(r.session.apply_typed(Field::Latency, "900"));
    assert_eq!(r.session.settings().record.latency_ms, MAX_LATENCY_MS);
    assert!(r.session.message().unwrap().contains("limited to 500 ms"));
    assert!(r.session.apply_typed(Field::Pads, "10"));
    assert_eq!(r.session.pad_count(), 10);
    assert!(r.session.apply_typed(Field::Pads, "3"));
    assert_eq!(r.session.pad_count(), 3);
    assert!(r.session.message().unwrap().contains("removed 7 from the end (Undo brings them back)"));
    r.session.undo();
    assert_eq!(r.session.pad_count(), 10);
    let name = Field::PadName { pad: 1 };
    r.session.begin_typing(name);
    assert_eq!(r.session.typed(name), Some("Snare"));
    for _ in 0..5 {
        r.session.key_down("backspace", NONE, false);
    }
    let shift = Modifiers { shift: true, ..NONE };
    r.session.key_down("b", shift, false);
    for k in ["i", "g", "space", "s", "n", "a", "r", "e", "2"] {
        r.session.key_down(k, NONE, false);
    }
    r.session.key_down("enter", NONE, false);
    assert_eq!(r.session.pad_label(1), "Big snare2");
    assert_eq!(r.session.message(), Some("Pad 2 is Big snare2"));
    r.session.set_export_format(drummachine_core::ExportFormat::Flac);
    assert_eq!(r.session.export_format(), drummachine_core::ExportFormat::Flac);
}

#[test]
fn a_selected_pass_plays_alone_shows_its_hits_on_the_strip_and_the_strip_edits_it() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("a"); // pass 1: the loop and a clap
    r.run(LOOP_FRAMES - 10_000 + 2_000);
    r.run(10_000);
    r.tap("s"); // pass 2: pass 1 and a tom
    r.run(LOOP_FRAMES + 2_000);
    r.session.toggle_arm();
    r.run(LOOP_FRAMES + 2_000);
    assert_eq!(r.session.rec_state(), RecState::Off);
    let ids: Vec<_> = r.session.timeline_blocks().iter().map(|b| b.id).collect();
    assert_eq!(ids.len(), 2);
    r.session.set_view(View::Song).unwrap();
    assert_eq!(r.session.play_beats(), 8.0);
    let tom = 5;
    let lit = |s: &Session, pad: usize| (0..s.strip_steps()).filter(|st| s.strip_is_on(pad, *st)).count();
    assert_eq!(lit(&r.session, tom), 0, "the step loop has no tom");

    // Select pass 2: it alone plays, over its own length, and its tom shows on the strip.
    assert!(r.session.select_pass(Some(ids[1])));
    assert_eq!(r.session.selected_pass(), Some(ids[1]));
    assert_eq!(r.session.play_beats(), 4.0, "the pass alone, not the song");
    assert_eq!(r.session.strip_steps(), 16);
    assert_eq!(lit(&r.session, tom), 1);
    // Pass 1 has no tom.
    assert!(r.session.select_pass(Some(ids[0])));
    assert_eq!(lit(&r.session, tom), 0);
    assert!(lit(&r.session, 4) >= 1, "its clap");
    // Solo plays a muted pass too.
    assert!(r.session.toggle_pass_muted(ids[0]));
    r.run(1_000);
    let loudest = (0..LOOP_FRAMES / 1000).map(|_| r.block(1000)).fold(0.0f32, f32::max);
    assert!(loudest > 0.0, "the selected pass sounds though muted");
    // A click on the strip edits the selected pass, not the step loop.
    let before = r.session.project().loop_.hits.clone();
    assert!(r.session.click_strip(tom, 3));
    assert_eq!(r.session.project().loop_.hits, before, "the step loop is untouched");
    assert_eq!(lit(&r.session, tom), 1, "the pass has the new tom");
    assert!(r.session.message().unwrap().contains("Pass 1: added a hit"));
    // Selecting it again clears the selection: the song plays again and the strip edits the loop.
    assert!(r.session.select_pass(Some(ids[0])));
    assert_eq!(r.session.selected_pass(), None);
    assert_eq!(r.session.play_beats(), 8.0);
    assert!(r.session.click_strip(tom, 3));
    assert!(r.session.step_is_on(tom, 3));

    // Removing the selected pass ends the selection; so does picking a view.
    assert!(r.session.select_pass(Some(ids[1])));
    assert!(r.session.delete_pass(ids[1]));
    assert_eq!(r.session.selected_pass(), None);
    assert!(r.session.select_pass(Some(ids[0])));
    r.session.set_view(View::Loop).unwrap();
    assert_eq!(r.session.selected_pass(), None);
}

#[test]
fn arming_a_recording_ends_the_selection_and_selecting_is_refused_while_recording() {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("a");
    r.run(LOOP_FRAMES - 10_000 + 2_000);
    r.session.toggle_arm();
    r.run(LOOP_FRAMES + 2_000);
    assert_eq!(r.session.rec_state(), RecState::Off);
    let id = r.session.timeline_blocks()[0].id;
    r.session.stop();
    assert!(r.session.select_pass(Some(id)));
    r.session.toggle_arm();
    r.session.toggle_play(); // playing from the start while armed starts the recording
    assert_eq!(r.session.selected_pass(), None, "the recording builds on the newest pass, not a soloed one");
    assert!(!r.session.select_pass(Some(id)));
    assert!(r.session.message().unwrap().contains("Stop the recording"));
}

#[test]
fn cloning_a_bar_grows_the_loop_after_it_and_undo_takes_it_back() {
    let mut r = rig(false);
    r.session.set_bars(2).unwrap();
    let before = r.session.project().loop_.clone();
    r.session.clone_bar(1).unwrap();
    assert_eq!(r.session.bars(), 3);
    assert_eq!(r.session.message(), Some("Cloned bar 2 to the end as bar 3 (the loop is 3 bars)"));
    assert_eq!(r.session.undo_label(), Some("cloning the bar"));
    assert!(r.session.undo());
    assert_eq!(r.session.project().loop_, before);
    r.session.set_bars(16).unwrap();
    assert!(r.session.clone_bar(0).is_err());
    assert_eq!(r.session.bars(), 16);
}

#[test]
fn a_cloned_bar_goes_on_the_end_of_the_loop() {
    let mut r = rig(false);
    r.session.set_bars(1).unwrap();
    r.session.clear_loop_strip().unwrap();
    r.session.set_bars(3).unwrap();
    let per = r.session.project().loop_.steps_per_bar();
    r.session.toggle_step(0, 2).unwrap(); // bar 1 only
    r.session.clone_bar(0).unwrap();
    assert_eq!(r.session.bars(), 4);
    assert!(r.session.step_is_on(0, 3 * per + 2), "the copy is the new last bar");
    assert!(!r.session.step_is_on(0, per + 2), "bar 2 is as it was");
    assert_eq!(r.session.message(), Some("Cloned bar 1 to the end as bar 4 (the loop is 4 bars)"));
}

/// A rig with a loop of `bars` bars where pad 0 has a step on step `b` of bar `b` only, so the bars can be told apart.
fn marked_bars(bars: u16) -> Rig {
    let mut r = rig(false);
    r.session.clear_loop_strip().unwrap();
    r.session.set_bars(bars).unwrap();
    let per = r.session.project().loop_.steps_per_bar();
    for b in 0..u32::from(bars) {
        r.session.toggle_step(0, b * per + b).unwrap();
    }
    r
}

/// Which bar's mark each bar of the loop holds.
fn bar_marks(r: &Rig) -> Vec<Option<u32>> {
    let per = r.session.project().loop_.steps_per_bar();
    (0..u32::from(r.session.bars())).map(|b| (0..per).find(|s| r.session.step_is_on(0, b * per + s))).collect()
}

#[test]
fn bars_are_picked_one_at_a_time_or_stretched_into_a_section() {
    let mut r = marked_bars(4);
    assert_eq!(r.session.bar_section(), None);
    assert!(r.session.pick_bar(1, false));
    assert_eq!(r.session.bar_section(), Some((1, 1)));
    assert!(r.session.pick_bar(3, true));
    assert_eq!(r.session.bar_section(), Some((1, 3)));
    assert!(r.session.message().unwrap().starts_with("Bars 2\u{2013}4 picked"));
    assert!(r.session.pick_bar(0, true), "stretching goes from the bar picked first");
    assert_eq!(r.session.bar_section(), Some((0, 2)));
    assert!(r.session.bar_in_section(1) && !r.session.bar_in_section(2));
    assert!(r.session.pick_bar(2, false));
    assert_eq!(r.session.bar_section(), Some((2, 1)));
    assert!(r.session.pick_bar(2, false), "the picked bar again lets go");
    assert_eq!(r.session.bar_section(), None);
    assert!(!r.session.pick_bar(4, false), "there is no bar 5");
    r.session.pick_bar(3, false);
    r.session.set_bars(2).unwrap();
    assert_eq!(r.session.bar_section(), None, "a section past a shorter loop's end is gone");
    assert!(r.session.move_bar_section(1).is_err(), "nothing picked");
}

#[test]
fn a_section_moves_a_bar_at_a_time_and_stays_picked_and_undo_takes_it_back() {
    let mut r = marked_bars(4);
    let before = r.session.project().loop_.clone();
    r.session.pick_bar(0, false);
    r.session.pick_bar(1, true);
    r.session.move_bar_section(1).unwrap();
    assert_eq!(bar_marks(&r), vec![Some(2), Some(0), Some(1), Some(3)]);
    assert_eq!(r.session.bar_section(), Some((1, 2)), "the section follows its bars");
    assert_eq!(r.session.message(), Some("Moved bars 1\u{2013}2 to bars 2\u{2013}3"));
    assert_eq!(r.session.undo_label(), Some("moving the bars"));
    r.session.move_bar_section(5).unwrap();
    assert_eq!(bar_marks(&r), vec![Some(2), Some(3), Some(0), Some(1)], "it stops at the end");
    r.session.move_bar_section(1).unwrap();
    assert!(r.session.message().unwrap().contains("cannot move later"));
    assert_eq!(bar_marks(&r), vec![Some(2), Some(3), Some(0), Some(1)]);
    assert!(r.session.undo());
    assert!(r.session.undo());
    assert_eq!(r.session.project().loop_, before);
}

#[test]
fn a_deleted_section_shortens_the_loop_and_undo_brings_it_back() {
    let mut r = marked_bars(4);
    let before = r.session.project().loop_.clone();
    r.session.pick_bar(1, false);
    r.session.pick_bar(2, true);
    r.session.delete_bar_section().unwrap();
    assert_eq!(r.session.bars(), 2);
    assert_eq!(bar_marks(&r), vec![Some(0), Some(3)]);
    assert_eq!(r.session.bar_section(), None);
    assert_eq!(r.session.message(), Some("Deleted bars 2\u{2013}3 (the loop is 2 bars)"));
    assert_eq!(r.session.undo_label(), Some("deleting the bars"));
    assert!(r.session.undo());
    assert_eq!(r.session.project().loop_, before);
    r.session.pick_bar(0, false);
    r.session.pick_bar(3, true);
    assert!(r.session.delete_bar_section().is_err(), "a loop keeps one bar");
    assert_eq!(r.session.bars(), 4);
}

#[test]
fn a_saved_section_lands_in_the_bank_and_loads_as_a_loop_of_its_bars() {
    let mut r = marked_bars(4);
    let before = r.session.project().loop_.clone();
    let bank = r.session.bank().len();
    r.session.pick_bar(2, false);
    r.session.pick_bar(3, true);
    let id = r.session.save_bar_section("").unwrap();
    assert_eq!(r.session.bank().len(), bank + 1);
    assert_eq!(r.session.project().loop_, before, "the strip is unchanged");
    assert_eq!(r.session.message(), Some("Saved bars 3\u{2013}4 to the bank as \"Bars 3\u{2013}4\""));
    assert_eq!(r.session.undo_label(), Some("saving the bars"));
    let saved = r.session.bank().iter().find(|s| s.id == id).unwrap().clone();
    assert_eq!(saved.beats(), 8);
    r.session.click_saved(id).unwrap();
    assert_eq!(bar_marks(&r), vec![Some(2), Some(3)], "it loads as two bars");
    assert!(r.session.undo());
    assert!(r.session.undo());
    assert_eq!(r.session.bank().len(), bank);
}

#[test]
fn sections_are_hidden_while_a_pass_is_selected() {
    let (mut r, _) = rig_with_selected_pass();
    assert!(!r.session.pick_bar(0, false));
    assert_eq!(r.session.bar_section(), None);
    assert!(!r.session.pick_steps(0, 1));
    assert_eq!(r.session.step_section(), None);
}

// ---- the loop bank and the arrangement (R2b) -----------------------------------------------------------------------------------

/// Saves the loop strip with a tom on `step` as "Tom", then takes the tom off the strip again.
fn save_tom(r: &mut Rig, step: u32) -> drummachine_core::SavedId {
    r.session.toggle_step(5, step).unwrap();
    let id = r.session.save_loop("Tom").unwrap();
    r.session.toggle_step(5, step).unwrap();
    id
}

fn tom_at(hits: &[Hit], at: u64) -> bool {
    hits.iter().any(|h| h.key == KeyId(5) && h.at == at)
}

#[test]
fn a_saved_loop_loads_onto_the_strip_is_renamed_and_deleted_and_each_step_undoes() {
    let mut r = rig(false);
    let starter = r.session.project().loop_.hits.clone();
    let id = save_tom(&mut r, 2);
    assert_eq!(r.session.bank().len(), 1);
    assert_eq!(r.session.bank()[0].name, "Tom");
    assert_eq!(r.session.project().loop_.hits, starter, "the strip is back to the starter");
    r.session.click_saved(id).unwrap();
    assert!(tom_at(&r.session.project().loop_.hits, 2 * 240), "loaded: the tom is on the strip");
    assert!(r.session.message().unwrap().contains("Loaded \"Tom\""));
    r.session.undo();
    assert_eq!(r.session.project().loop_.hits, starter, "undoing the load");
    r.session.rename_saved(id, "Big tom").unwrap();
    assert_eq!(r.session.bank()[0].name, "Big tom");
    r.session.undo();
    assert_eq!(r.session.bank()[0].name, "Tom");
    // typed: the field opens with the name, a whole text is taken (the phone), and an empty or missing one is refused
    let field = Field::SavedName { id };
    r.session.begin_typing(field);
    assert_eq!(r.session.typed(field), Some("Tom"));
    for k in ["backspace", "backspace", "backspace", "k", "i", "c", "k", "enter"] {
        r.session.key_down(k, NONE, false);
    }
    assert_eq!(r.session.typing(), None);
    assert_eq!(r.session.bank()[0].name, "kick");
    assert!(r.session.apply_typed(field, "Snare roll"));
    assert_eq!(r.session.bank()[0].name, "Snare roll");
    assert!(!r.session.apply_typed(field, "  "));
    r.session.begin_typing(field);
    r.session.key_down("escape", NONE, false);
    assert_eq!(r.session.bank()[0].name, "Snare roll", "Escape leaves the name");
    r.session.undo();
    r.session.undo();
    assert_eq!(r.session.bank()[0].name, "Tom");
    r.session.begin_typing(Field::SavedName { id: drummachine_core::SavedId(99) });
    assert_eq!(r.session.typing(), None, "no such saved loop");
    let unnamed = r.session.save_loop("  ").unwrap();
    assert_eq!(r.session.bank()[1].name, "Loop 1", "an empty name is numbered");
    r.session.delete_saved(unnamed).unwrap();
    assert_eq!(r.session.bank().len(), 1);
    r.session.undo();
    assert_eq!(r.session.bank().len(), 2, "undoing the removal");
}

#[test]
fn a_saved_loop_clicked_while_recording_goes_in_from_the_next_bar_is_heard_and_kept_in_the_pass() {
    let mut r = rig_with(false, true);
    r.session.set_bars(2).unwrap();
    let id = save_tom(&mut r, 0); // a tom on the first step of the saved loop
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.session.click_saved(id).unwrap();
    assert!(r.session.message().unwrap().contains("from bar 2"), "{:?}", r.session.message());
    assert!(r.session.project().passes.is_empty(), "nothing is a pass until the trip ends");
    // heard at once: what plays now has the tom at the start of bar 2
    match r.session.source() {
        LoopSource::Hits { hits, length } => {
            assert_eq!(length, 8 * 960);
            assert!(tom_at(&hits, 3_840), "the saved loop's tom plays from bar 2");
            assert!(!tom_at(&hits, 0), "not in bar 1, which had begun");
        }
        other => panic!("expected the mix to play, got {other:?}"),
    }
    r.run(2 * LOOP_FRAMES - 10_000 + 2_000);
    let p = r.session.project();
    assert_eq!(p.passes.len(), 1, "a trip with only a saved loop put in is a pass");
    assert!(tom_at(&p.passes[0].hits, 3_840));
    assert!(!tom_at(&p.passes[0].hits, 0));
    // Clicked in the last bar of a trip: it is too late for it, so it starts the next trip.
    r.run(LOOP_FRAMES + 10_000);
    r.session.click_saved(id).unwrap();
    assert!(r.session.message().unwrap().contains("next pass"), "{:?}", r.session.message());
    r.run(LOOP_FRAMES - 10_000 + 2_000); // the second trip ends (nothing in it, so no pass), the third begins with the tom from its start
    assert_eq!(r.session.project().passes.len(), 1);
    r.session.toggle_arm();
    r.run(2 * LOOP_FRAMES + 2_000);
    let p = r.session.project();
    assert_eq!(p.passes.len(), 2);
    assert!(tom_at(&p.passes[1].hits, 0), "the third trip's pass has the tom from bar 1");
    assert!(tom_at(&p.passes[1].hits, 3_840), "and the earlier one, built on");
}

#[test]
fn saved_loops_line_up_on_the_arrangement_play_in_its_view_move_and_remove_with_undo() {
    let mut r = rig(false);
    let one = r.session.save_loop("One").unwrap();
    r.session.set_bars(2).unwrap();
    let two = r.session.save_loop("Two").unwrap();
    assert_eq!(r.session.arrange_saved(one).unwrap(), 0);
    assert_eq!(r.session.arrange_saved(two).unwrap(), 1);
    assert_eq!(r.session.project().arrangement.clips[1].bar(), 1, "after the one-bar clip");
    assert_eq!(r.session.arrangement_bars(), 3);
    r.session.set_view(View::Arrangement).unwrap();
    assert_eq!(r.session.play_beats(), 12.0, "the arrangement plays over its three bars");
    r.session.move_clip(1, 4).unwrap();
    assert_eq!(r.session.arrangement_bars(), 6);
    assert_eq!(r.session.play_beats(), 24.0);
    r.session.undo();
    assert_eq!(r.session.project().arrangement.clips[1].bar(), 1, "undoing the move");
    r.session.remove_clip(0).unwrap();
    r.session.remove_clip(0).unwrap();
    assert_eq!(r.session.view(), View::Loop, "an empty arrangement plays the loop");
    r.session.undo();
    assert_eq!(r.session.project().arrangement.clips.len(), 1);
    // removing a saved loop takes its clips off the arrangement
    r.session.delete_saved(two).unwrap();
    assert!(r.session.project().arrangement.is_empty());
    assert!(r.session.message().unwrap().contains("1 clip from the arrangement"));
}

#[test]
fn short_clips_added_to_the_arrangement_sit_back_to_back_and_it_plays_to_the_exact_end_of_the_last() {
    let mut r = marked_bars(1);
    r.session.set_resolution(Grid::SixtyFourth).unwrap();
    let bar = r.session.save_loop("Bar").unwrap();
    assert!(r.session.pick_steps(8, 10));
    let short = r.session.save_step_section("").unwrap();
    assert_eq!(r.session.bank().iter().find(|s| s.id == short).unwrap().length, 180);
    // a bar, then the three-step clip twice: each goes right after the last one's exact end
    r.session.arrange_saved(bar).unwrap();
    r.session.arrange_saved(short).unwrap();
    assert_eq!(r.session.message(), Some("\"Bar 1 beat 1 step 9 \u{b7} 1/64 \u{d7}3\" is on the arrangement at bar 2"));
    r.session.arrange_saved(short).unwrap();
    let ats: Vec<u64> = r.session.project().arrangement.clips.iter().map(|c| c.at).collect();
    assert_eq!(ats, vec![0, 3840, 3840 + 180]);
    assert!(r.session.message().unwrap().ends_with("at bar 2 + 3/64 of a bar"), "{:?}", r.session.message());
    assert_eq!(r.session.arrangement_bars(), 2, "the lane still shows whole bars");
    r.session.set_view(View::Arrangement).unwrap();
    assert_eq!(r.session.play_beats(), (3840.0 + 360.0) / 960.0, "it plays to the tick its last clip ends");
    // the clips show at their exact length, and repeating one fills straight after it
    let blocks = r.session.clip_blocks();
    assert_eq!((blocks[2].at, blocks[2].len, blocks[2].bars), (4020, 180, 1));
    assert_eq!(r.session.clip_repeat_room(2, true, 4), 4, "four more fit after it");
    assert_eq!(r.session.repeat_clip(2, 2).unwrap(), 2);
    let ats: Vec<u64> = r.session.project().arrangement.clips.iter().map(|c| c.at).collect();
    assert_eq!(ats, vec![0, 3840, 4020, 4200, 4380]);
    assert_eq!(r.session.play_beats(), (4380.0 + 180.0) / 960.0);
    assert!(r.session.undo());
    assert_eq!(r.session.play_beats(), (3840.0 + 360.0) / 960.0);
}

#[test]
fn the_arrangement_view_exports_the_arrangement() {
    let dir = temp_dir("arrangement");
    let mut r = rig(false);
    let one = r.session.save_loop("One").unwrap();
    r.session.arrange_saved(one).unwrap();
    r.session.arrange_saved(one).unwrap();
    r.session.arrange_saved(one).unwrap();
    r.session.set_view(View::Arrangement).unwrap();
    let path = dir.join("arr.wav");
    r.session.export_mix(&path).unwrap();
    let s = seconds_of(&path);
    assert!((7.2..8.4).contains(&s), "three one-bar clips at 100 BPM and the ring-out: {s} s");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_follower_gets_the_bank_and_the_arrangement_with_the_project() {
    let mut leader = rig(false);
    let one = leader.session.save_loop("One").unwrap();
    leader.session.arrange_saved(one).unwrap();
    let mut follower = rig(false);
    follower.session.follow(leader.session.project().clone()).unwrap();
    assert_eq!(follower.session.bank().len(), 1);
    assert_eq!(follower.session.bank()[0].name, "One");
    assert_eq!(follower.session.project().arrangement.clips.len(), 1);
    // and through the wire format collab and live use
    let json = drummachine_core::file::to_json(leader.session.project()).unwrap();
    let back = drummachine_core::file::from_json(&json).unwrap();
    assert_eq!(back.bank, leader.session.project().bank);
    assert_eq!(back.arrangement, leader.session.project().arrangement);
}

// ---- editing a selected pass (Q33) ---------------------------------------------------------------------------------------------

/// One recorded one-bar pass (the loop and a clap), selected; returns its id.
fn rig_with_selected_pass() -> (Rig, drummachine_core::model::PassId) {
    let mut r = rig_with(false, true);
    r.session.toggle_arm();
    r.session.toggle_play();
    r.run(10_000);
    r.tap("a");
    r.run(LOOP_FRAMES - 10_000 + 2_000);
    r.session.toggle_arm();
    r.run(LOOP_FRAMES + 2_000);
    r.session.stop();
    let id = r.session.timeline_blocks()[0].id;
    assert!(r.session.select_pass(Some(id)));
    (r, id)
}

#[test]
fn a_strip_click_edits_the_selected_pass_and_not_the_loop_and_undo_takes_it_back() {
    let (mut r, id) = rig_with_selected_pass();
    let (tom, clap) = (5, 4);
    let loop_before = r.session.project().loop_.hits.clone();
    let pass_before = r.session.project().pass(id).unwrap().hits.clone();
    assert!(r.session.strip_is_on(clap, 1), "the recorded clap shows (snapped to step 2 of 16, counting from 1)");
    // add a tom on step 5, take the recorded clap off
    assert!(r.session.click_strip(tom, 5));
    assert!(r.session.strip_is_on(tom, 5));
    assert!(r.session.click_strip(clap, 1));
    assert!(!r.session.strip_is_on(clap, 1), "the recorded clap is gone, whatever its raw tick");
    let hits = &r.session.project().pass(id).unwrap().hits;
    assert!(tom_at(hits, 5 * 240) && hits.len() == pass_before.len(), "one added, one removed");
    assert_eq!(r.session.project().loop_.hits, loop_before, "the step loop is untouched");
    assert_eq!(r.session.selected_pass(), Some(id), "the pass stays selected");
    // each edit is its own undo, and the message says what it was
    assert!(r.session.undo());
    assert!(r.session.message().unwrap().contains("Undid the pass edit"), "{:?}", r.session.message());
    assert!(r.session.strip_is_on(clap, 1));
    assert!(r.session.undo());
    assert_eq!(r.session.project().pass(id).unwrap().hits, pass_before);
    // a click again toggles it back on
    assert!(r.session.click_strip(clap, 1));
    assert!(!r.session.strip_is_on(clap, 1));
    assert!(r.session.click_strip(clap, 1));
    assert!(r.session.strip_is_on(clap, 1));
}

#[test]
fn an_edited_pass_is_what_plays_exports_and_syncs() {
    let dir = temp_dir("pass-edit");
    let (mut r, id) = rig_with_selected_pass();
    let tom = 5;
    // the selected pass is what plays: the source carries the edit
    assert!(r.session.click_strip(tom, 7));
    match r.session.source() {
        LoopSource::Pass(p) => assert_eq!(p, id),
        other => panic!("expected the pass, got {other:?}"),
    }
    assert!(tom_at(&r.session.project().pass(id).unwrap().hits, 7 * 240));
    // export (a selected pass plays alone) is a different render with the edit than without it
    let with = dir.join("with.wav");
    r.session.export_mix(&with).unwrap();
    assert!(r.session.click_strip(tom, 7));
    let without = dir.join("without.wav");
    r.session.export_mix(&without).unwrap();
    assert_ne!(std::fs::read(&with).unwrap(), std::fs::read(&without).unwrap(), "re-render reflects the edited pass");
    // sync: a follower gets the edited pass with the project
    assert!(r.session.click_strip(tom, 7));
    let mut follower = rig(false);
    follower.session.follow(r.session.project().clone()).unwrap();
    assert!(tom_at(&follower.session.project().pass(id).unwrap().hits, 7 * 240));
    let json = drummachine_core::file::to_json(r.session.project()).unwrap();
    let back = drummachine_core::file::from_json(&json).unwrap();
    assert_eq!(back.pass(id).unwrap().hits, r.session.project().pass(id).unwrap().hits);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_strip_click_past_the_end_of_a_pass_is_an_error_and_changes_nothing() {
    let (mut r, id) = rig_with_selected_pass();
    assert!(!r.session.click_strip(5, 16), "step 16 is past a one-bar pass");
    assert!(r.session.project().pass(id).is_some());
    assert!(r.session.project().loop_.hits.iter().all(|h| h.key != KeyId(5)));
}

// ---- hearing a pad while its plugins are edited --------------------------------------------------------------------------------

/// The loudest sample over `frames` frames rendered in blocks of 500.
fn loudest(r: &mut Rig, frames: usize) -> f32 {
    (0..frames / 500).map(|_| r.block(500)).fold(0.0f32, f32::max)
}

#[test]
fn a_held_pad_is_retriggered_with_the_new_sound_when_a_plugin_setting_changes() {
    let mut r = rig_with(false, true);
    let gate = 3; // the starter's open hat is a gate pad: held, it sounds until released
    r.session.key_down("v", NONE, false);
    r.run(2_000);
    let before = loudest(&mut r, 2_000);
    assert!(before > 0.01, "the held pad sounds: {before}");
    r.session.add_plugin(gate, "weirdnet.gain").unwrap();
    // bring the gain right down: only a retrigger can make the held pad quieter
    r.session.set_param(gate, 0, "gain_db", Param::Float(-60.0)).unwrap();
    r.run(12_000); // the retrigger goes out once the last one is 100 ms old, and the old voice releases
    assert!(r.session.is_lit(gate), "the key is still held");
    let after = loudest(&mut r, 4_000);
    assert!(after < before / 10.0, "the held pad now sounds with the plugin: {after} against {before}");
    r.session.key_up("v", NONE);
}

#[test]
fn audition_holds_a_pad_without_a_hand_and_a_value_can_be_typed_while_it_sounds() {
    let mut r = rig_with(false, true);
    let gate = 3;
    assert!(r.session.set_audition(gate, true));
    assert!(r.session.is_auditioning(gate) && r.session.is_held(gate) && r.session.is_lit(gate));
    r.run(2_000);
    assert!(loudest(&mut r, 2_000) > 0.01, "the pad sounds with nobody touching it");
    r.session.add_plugin(gate, "weirdnet.gain").unwrap();
    // type the value into the plugin's field while the pad is held
    r.session.begin_typing(Field::Param { pad: gate, index: 0, name: "gain_db" });
    assert!(r.session.typing().is_some());
    assert!(r.session.is_held(gate), "typing does not let go of it");
    for k in ["backspace", "backspace", "backspace", "backspace", "backspace", "-", "6", "0", "enter"] {
        r.session.key_down(k, NONE, false);
    }
    assert_eq!(r.session.typing(), None);
    r.run(12_000);
    assert!(loudest(&mut r, 4_000) < 0.05, "the typed value was heard through a retrigger");
    // letting go, and the end of the hold when the window loses focus
    assert!(!r.session.set_audition(gate, false));
    assert!(!r.session.is_held(gate));
    assert!(r.session.set_audition(gate, true));
    r.session.focus_lost();
    assert!(!r.session.is_auditioning(gate));
    assert!(!r.session.set_audition(99, true), "no such pad");
}

#[test]
fn a_change_to_a_pad_that_is_not_held_retriggers_nothing() {
    let mut r = rig_with(false, true);
    r.session.add_plugin(3, "weirdnet.gain").unwrap();
    r.run(12_000);
    assert!(loudest(&mut r, 2_000) < 1e-6, "silent: nothing was pressed");
    assert!(!r.session.is_lit(3));
}

#[test]
fn a_tempo_from_the_session_transport_is_taken_while_following_and_is_not_an_undoable_change() {
    let mut r = rig(false);
    r.session.set_read_only(Some("following the host".into()));
    assert!(r.session.set_bpm(90.0).is_err(), "a follower cannot edit the tempo itself");
    let label = r.session.undo_label().map(str::to_string);
    assert!(r.session.transport_tempo(90.0).unwrap());
    assert_eq!(r.session.bpm(), 90.0);
    assert_eq!(r.session.message(), Some("Tempo 90 BPM from the session"));
    assert_eq!(r.session.undo_label().map(str::to_string), label, "nothing to undo");
    assert!(!r.session.transport_tempo(90.0).unwrap(), "the same tempo again changes nothing");
    assert!(r.session.transport_tempo(9_999.0).unwrap());
    assert_eq!(r.session.bpm(), drummachine_core::time::Tempo::MAX_BPM, "held to the range");
    assert!(r.session.transport_tempo(f64::NAN).is_err());
}

#[test]
fn a_clip_can_move_past_five_hundred_bars_and_arrangement_mode_plays_it() {
    let mut r = rig(false);
    let id = r.session.save_loop("Verse").unwrap();
    r.session.arrange_saved(id).unwrap();
    r.session.move_clip(0, 500).unwrap();
    assert_eq!(r.session.arrangement_bars(), 501);
    r.session.nudge_clip(0, 500).unwrap();
    assert_eq!(r.session.arrangement_bars(), 1001);
    r.session.set_view(View::Arrangement).unwrap();
    assert_eq!(r.session.view(), View::Arrangement);
    r.session.toggle_play();
    assert!(r.session.is_playing());
}

#[test]
fn a_new_project_is_the_starter_kit_and_clears_the_arrangement() {
    let mut r = rig(false);
    let id = r.session.save_loop("Verse").unwrap();
    r.session.arrange_saved(id).unwrap();
    r.session.set_bpm(140.0).unwrap();
    assert!(r.session.is_dirty());
    r.session.new_project().unwrap();
    assert!(!r.session.is_dirty());
    assert!(r.session.folder().is_none());
    assert_eq!(r.session.pad_count(), 8);
    assert_eq!(r.session.bpm(), 100.0);
    assert_eq!(r.session.bars(), 1);
    assert!(r.session.project().arrangement.is_empty());
    assert!(r.session.project().passes.is_empty());
    assert_eq!(r.session.message(), Some("Started a new project"));
    assert!(!r.session.undo(), "starting new is not undone, like opening a file");
}

#[test]
fn every_pad_can_go_and_a_stock_sound_or_a_blank_pad_fills_an_empty_kit() {
    let mut r = rig(false);
    while r.session.pad_count() > 0 {
        r.session.remove_pad(0).unwrap();
    }
    assert_eq!(r.session.pad_count(), 0);
    r.session.project().validate().unwrap();
    r.session.toggle_play();
    assert!(r.session.is_playing());
    r.session.toggle_play();
    let dir = std::env::temp_dir().join(format!("dm-empty-export-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav = dir.join("empty.wav");
    r.session.export_mix(&wav).unwrap();
    assert!(wav.is_file());
    let _ = std::fs::remove_file(&wav);
    let _ = std::fs::remove_dir(&dir);
    let blank = r.session.add_pad(None).unwrap();
    assert_eq!(blank, 0);
    assert!(r.session.project().keys[0].instrument.is_none());
    r.session.remove_pad(0).unwrap();
    let kick = r.session.add_stock_pad("Kick").unwrap();
    assert_eq!(kick, 0);
    assert_eq!(r.session.pad_label(0), "Kick");
    assert!(r.session.project().keys[0].instrument.is_some());
    r.session.project().validate().unwrap();
    assert!(r.session.add_stock_pad("no-such").is_err());
}

#[test]
fn the_arrangement_height_is_remembered_in_settings() {
    let mut r = rig(false);
    assert_eq!(r.session.arrangement_height(), crate::layout::DEFAULT_ARRANGEMENT_HEIGHT);
    r.session.set_arrangement_height(80.0);
    assert_eq!(r.session.arrangement_height(), 80.0);
    r.session.reset_arrangement_height();
    assert_eq!(r.session.arrangement_height(), crate::layout::DEFAULT_ARRANGEMENT_HEIGHT);
}

#[test]
fn clearing_the_arrangement_and_the_bank_is_one_undo_each() {
    let mut r = rig(false);
    let id = r.session.save_loop("Verse").unwrap();
    r.session.arrange_saved(id).unwrap();
    r.session.clear_arrangement().unwrap();
    assert!(r.session.project().arrangement.is_empty());
    assert_eq!(r.session.bank().len(), 1);
    assert!(r.session.undo());
    assert_eq!(r.session.arrangement_bars(), 1);
    r.session.clear_bank().unwrap();
    assert!(r.session.bank().is_empty());
    assert!(r.session.project().arrangement.is_empty());
    assert!(r.session.undo());
    assert_eq!(r.session.bank().len(), 1);
    assert_eq!(r.session.arrangement_bars(), 1);
}

#[test]
fn the_loop_label_width_is_remembered_in_settings() {
    let mut r = rig(false);
    assert_eq!(r.session.loop_label_width(), crate::layout::DEFAULT_LABEL_WIDTH);
    r.session.set_loop_label_width(120.0);
    assert_eq!(r.session.loop_label_width(), 120.0);
    r.session.reset_loop_label_width();
    assert_eq!(r.session.loop_label_width(), crate::layout::DEFAULT_LABEL_WIDTH);
}

#[test]
fn seeking_the_playhead_parks_it_and_play_starts_there() {
    let mut r = rig(false);
    r.session.set_bars(4).unwrap();
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!(at.abs() < 0.15, "starts at 0, got {at}");
    r.session.seek_beats(4.4);
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!((at - 4.0).abs() < 0.15, "parked at beat 4, got {at}");
    r.session.seek_beats_snapped(6.1, true);
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!((at - 8.0).abs() < 0.15, "snap to a bar, got {at}");
    r.session.seek_beats(4.0);
    r.block(256);
    r.session.toggle_play();
    r.run(1000);
    let at = r.session.playhead_beats().unwrap();
    assert!(at >= 4.0, "play continues from the seek, got {at}");
    assert!(at < 8.0, "not from the start, got {at}");
}

#[test]
fn seeking_while_playing_jumps_and_keeps_playing() {
    let mut r = rig(false);
    r.session.set_bars(4).unwrap();
    r.session.toggle_play();
    r.run(2000);
    let before = r.session.playhead_beats().unwrap();
    r.session.seek_beats(8.0);
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!((at - 8.0).abs() < 0.6, "jumped to beat 8, got {at} (was {before})");
    assert!(r.session.is_playing());
}

#[test]
fn a_seek_in_a_collab_session_is_a_locate_request() {
    let mut r = rig(false);
    r.session.set_external_transport(true);
    r.session.seek_beats(3.2);
    assert_eq!(r.session.take_locate_request(), Some(3.0));
    assert_eq!(r.session.take_locate_request(), None);
    assert_eq!(r.session.take_transport_request(), None);
}

#[test]
fn reordering_the_bank_is_one_undo_and_leaves_clips_in_place() {
    let mut r = rig(false);
    let a = r.session.save_loop("A").unwrap();
    let _b = r.session.save_loop("B").unwrap();
    let c = r.session.save_loop("C").unwrap();
    r.session.arrange_saved(a).unwrap();
    r.session.move_saved(a, 2).unwrap();
    assert_eq!(r.session.bank().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["B", "C", "A"]);
    assert_eq!(r.session.project().arrangement.clips[0].saved, a);
    assert!(r.session.undo());
    assert_eq!(r.session.bank().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
    assert_eq!(r.session.project().arrangement.clips[0].saved, a);
    r.session.move_saved(c, 0).unwrap();
    assert_eq!(r.session.bank().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["C", "A", "B"]);
}

/// Four one-bar clips of the starter loop on the arrangement, showing.
fn four_bar_arrangement() -> Rig {
    let mut r = rig(false);
    r.session.set_bars(1).unwrap();
    let a = r.session.save_loop("A").unwrap();
    for _ in 0..4 {
        r.session.arrange_saved(a).unwrap();
    }
    r.session.set_view(View::Arrangement).unwrap();
    assert_eq!(r.session.play_beats(), 16.0);
    r
}

const BAR: usize = LOOP_FRAMES; // the starter loop's bar at 100 BPM

impl Rig {
    /// Renders `frames` in blocks of 1000, polling after each, and returns the left channel.
    fn hear(&mut self, frames: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames);
        let mut left = frames;
        while left > 0 {
            let n = left.min(1000);
            out.extend(self.sink.render_block(n).unwrap().chunks(2).map(|f| f[0]));
            self.session.poll();
            left -= n;
        }
        out
    }
}

#[test]
fn a_loop_range_on_the_arrangement_plays_into_it_and_goes_round_without_a_seam() {
    let mut r = four_bar_arrangement();
    r.session.set_loop_range(4, 12).unwrap();
    assert_eq!(r.session.loop_range(), Some(drummachine_core::model::LoopRange::beats(4, 12, true)));
    assert_eq!(r.session.play_beats(), 16.0, "the ruler still shows the whole arrangement");
    r.session.toggle_play();
    let mut furthest: f64 = 0.0;
    let mut heard = Vec::new();
    for _ in 0..((7 * BAR + BAR / 2) / 1000) {
        heard.extend(r.hear(1000));
        furthest = furthest.max(r.session.playhead_beats().unwrap());
    }
    assert!(furthest < 12.0, "never past the range's end, got {furthest}");
    let at = r.session.playhead_beats().unwrap();
    // a bar to the range, three trips of two bars, and half a bar
    assert!((at - 6.0).abs() < 0.2, "half a bar into the fourth trip, got {at}");
    assert!(r.session.live().region().is_some_and(|g| !g.before), "the range's own scene plays once the song reaches it");
    // every trip sounds the same, sample for sample: the lead-in's swap and the wraps leave no seam
    let trip = |n: usize| &heard[BAR + n * 2 * BAR..BAR + (n + 1) * 2 * BAR];
    assert!(trip(1).iter().zip(trip(2)).all(|(a, b)| (a - b).abs() < 1e-6), "trips two and three match");
    assert!(trip(0).iter().zip(trip(1)).all(|(a, b)| (a - b).abs() < 1e-6), "the first trip, entered from the lead-in, matches too");
    assert!(trip(1).iter().any(|s| s.abs() > 0.01), "and it is not silence");
}

#[test]
fn starting_after_the_range_plays_to_the_end_then_goes_round_it() {
    let mut r = four_bar_arrangement();
    r.session.set_loop_range(4, 12).unwrap();
    r.session.seek_beats(13.0);
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!((at - 13.0).abs() < 0.15, "parked after the range, got {at}");
    r.session.toggle_play();
    r.run(BAR); // to beat 17: past the end, wrapped to the start
    let at = r.session.playhead_beats().unwrap();
    assert!(at < 4.0, "wrapped to the start, got {at}");
    r.run(3 * BAR);
    let at = r.session.playhead_beats().unwrap();
    assert!((4.0..12.0).contains(&at), "then round the range, got {at}");
}

#[test]
fn the_loop_range_toggles_with_l_keeps_its_place_types_and_undoes() {
    let mut r = four_bar_arrangement();
    assert!(r.session.loop_range().unwrap().is_unset());
    r.tap("l");
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start / 960, range.end / 960, range.on), (0, 16, true), "four bars from the playhead's bar");
    r.session.type_loop_start("2").unwrap();
    r.session.type_loop_end("3.3").unwrap();
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start / 960, range.end / 960), (4, 10));
    assert!(r.session.type_loop_end("1").is_err(), "the end comes after the start");
    assert!(r.session.type_loop_start("0").is_err());
    r.tap("l");
    let off = r.session.loop_range().unwrap();
    assert_eq!((off.start / 960, off.end / 960, off.on), (4, 10, false), "off keeps the range");
    assert!(r.session.live().region().is_none());
    r.session.undo();
    assert!(r.session.loop_range().unwrap().on, "undo turns it back on");
    // the song has its own range
    r.session.set_view(View::Loop).unwrap();
    assert_eq!(r.session.loop_range(), None, "the loop strip has no range");
    assert_eq!(r.session.project().timeline_loop, drummachine_core::model::LoopRange::default());
}

#[test]
fn rewind_goes_to_the_range_start_when_it_is_on_else_to_bar_one() {
    let mut r = four_bar_arrangement();
    r.session.seek_beats(9.0);
    r.session.key_down("home", NONE, false);
    r.block(256);
    assert!(r.session.playhead_beats().unwrap().abs() < 0.15, "no range: bar 1");
    assert!(r.session.rewind_label().contains("start, bar 1"));
    r.session.set_loop_range(8, 12).unwrap();
    assert!(r.session.rewind_label().contains("loop start, bar 3"));
    r.session.toggle_play();
    r.run(BAR + BAR / 2);
    r.session.rewind();
    r.block(256);
    let at = r.session.playhead_beats().unwrap();
    assert!((at - 8.0).abs() < 0.2, "playing, it jumps to the range's start, got {at}");
    assert!(r.session.is_playing(), "and plays on");
    r.session.toggle_loop_range().unwrap();
    r.session.rewind();
    r.block(256);
    assert!(r.session.playhead_beats().unwrap() < 0.2, "a range turned off: the song's start");
}

#[test]
fn clearing_the_loop_strip_empties_its_hits_only_and_is_one_undo() {
    let mut r = rig(false);
    let saved = r.session.save_loop("Kept").unwrap();
    r.session.arrange_saved(saved).unwrap();
    let before = r.session.project().clone();
    assert!(!before.loop_.hits.is_empty());
    r.session.clear_loop_strip().unwrap();
    let p = r.session.project();
    assert!(p.loop_.hits.is_empty());
    assert_eq!((p.loop_.beats(), p.loop_.subdivision), (before.loop_.beats(), before.loop_.subdivision), "the length stays");
    assert_eq!(p.keys, before.keys, "pads and their sounds stay");
    assert_eq!(p.instruments, before.instruments);
    assert_eq!(p.tempo, before.tempo);
    assert_eq!(p.bank, before.bank, "saved loops are not touched");
    assert_eq!(p.arrangement, before.arrangement, "nor the arrangement");
    r.session.clear_loop_strip().unwrap();
    assert_eq!(r.session.message(), Some("The loop is already empty"));
    assert!(r.session.undo());
    assert_eq!(r.session.project(), &before, "one undo brings every hit back");
}

#[test]
fn the_loop_range_fields_show_and_take_bar_or_bar_beat() {
    let mut r = four_bar_arrangement();
    r.session.set_loop_range(4, 12).unwrap();
    assert_eq!(r.session.field_text(crate::session::Field::LoopStart).as_deref(), Some("2"));
    assert_eq!(r.session.field_text(crate::session::Field::LoopEnd).as_deref(), Some("4"));
    assert!(r.session.apply_typed(crate::session::Field::LoopStart, "1.3"));
    assert!(r.session.apply_typed(crate::session::Field::LoopEnd, "3.2"));
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start, range.end), (2 * 960, 9 * 960));
    assert_eq!(r.session.field_text(crate::session::Field::LoopStart).as_deref(), Some("1.3"));
}

#[test]
fn dragging_a_clip_edge_repeats_it_into_free_bars_and_stops_at_a_taken_one() {
    let mut r = rig(false);
    r.session.set_bars(1).unwrap();
    let a = r.session.save_loop("A").unwrap();
    r.session.set_bars(2).unwrap();
    let b = r.session.save_loop("B").unwrap();
    r.session.arrange_saved(b).unwrap(); // bars 1-2
    r.session.move_clip(0, 2).unwrap(); // bars 3-4
    let other = r.session.arrange_saved(a).unwrap();
    r.session.move_clip(other, 9).unwrap(); // bar 10
    assert_eq!(r.session.clip_repeat_room(0, true, 10), 2, "bars 5-6 and 7-8 are free; 9-10 holds A");
    assert_eq!(r.session.repeat_clip(0, 5).unwrap(), 2);
    assert!(r.session.message().unwrap().contains("stopped"));
    let bars: Vec<u16> = r.session.project().arrangement.clips.iter().filter(|c| c.saved == b).map(|c| c.bar()).collect();
    assert_eq!(bars, [2, 4, 6], "whole loop lengths, as clips of their own");
    assert_eq!(r.session.repeat_clip(0, -3).unwrap(), 1, "back: bars 1-2, then bar 1 ends it");
    r.session.remove_clip(1).unwrap();
    assert_eq!(r.session.project().arrangement.clips.len(), 4, "a repeat removes on its own");
    r.session.undo();
    r.session.undo();
    r.session.undo();
    assert_eq!(r.session.project().arrangement.clips.len(), 2, "each drag was one undo");
}

fn typing_now(r: &Rig) -> (String, (usize, usize)) {
    (r.session.typing().unwrap().1.to_string(), r.session.typing_caret().unwrap())
}

#[test]
fn a_field_has_a_caret_that_moves_inserts_deletes_and_selects() {
    use crate::session::Field;
    let mut r = rig(false);
    r.session.begin_typing(Field::Tempo);
    assert_eq!(typing_now(&r), ("100".into(), (3, 3)), "opens with the caret at the end");
    r.tap("left");
    r.tap("left");
    r.tap("5");
    assert_eq!(typing_now(&r), ("1500".into(), (2, 2)), "typed at the caret, not at the end");
    r.tap("delete");
    assert_eq!(typing_now(&r).0, "150", "Delete takes the character after the caret");
    r.tap("backspace");
    assert_eq!(typing_now(&r), ("10".into(), (1, 1)), "Backspace the one before");
    r.tap("home");
    r.tap("backspace");
    assert_eq!(typing_now(&r).0, "10", "nothing before the start");
    r.tap("end");
    assert_eq!(typing_now(&r).1, (2, 2));
    r.session.key_down("left", Modifiers { shift: true, ..NONE }, false);
    r.session.key_down("left", Modifiers { shift: true, ..NONE }, false);
    assert_eq!(typing_now(&r).1, (0, 2), "Shift+Left selects");
    assert_eq!(r.session.typing_selection().as_deref(), Some("10"));
    r.tap("9");
    assert_eq!(typing_now(&r), ("9".into(), (1, 1)), "typing replaces the selection");
    r.session.key_down("a", CTRL, false);
    assert_eq!(typing_now(&r).1, (1, 0), "Ctrl+A selects all");
    r.session.typing_paste("12x4");
    assert_eq!(typing_now(&r).0, "124", "paste keeps what the field takes");
    r.session.set_typing_caret(1, false);
    r.tap("enter");
    assert_eq!(r.session.bpm(), 124.0);
}

#[test]
fn a_point_and_a_minus_go_only_where_the_field_takes_them_and_words_jump() {
    use crate::session::Field;
    let mut r = rig(false);
    r.session.begin_typing(Field::Tempo);
    r.session.typing_paste("..");
    assert_eq!(typing_now(&r).0, "100.", "one point");
    r.session.begin_typing(Field::PadName { pad: 0 });
    r.session.typing_paste(" two words");
    r.session.key_down("left", CTRL, false);
    assert_eq!(typing_now(&r).1.0, r.session.typing().unwrap().1.len() - 5, "to the start of the last word");
    r.session.key_down("left", CTRL, false);
    r.tap("-");
    assert!(r.session.typing().unwrap().1.contains("-two"), "a name takes a hyphen at the caret");
}

#[test]
fn compare_lines_another_loop_up_in_time_for_notation_only() {
    use drummachine_core::quantize::Grid;
    let mut r = rig(false);
    // the strip: 4 beats at 1/16 (starter); Loop A has pad 0 on step 0 only
    r.session.set_bars(1).unwrap();
    let empty = r.session.save_loop("Empty").unwrap();
    r.session.clear_loop_strip().unwrap();
    r.session.toggle_step(0, 0).unwrap();
    let a = r.session.save_loop("A").unwrap();
    // a half-bar-shifted 2-beat loop on a 1/8 grid: pad 1 on its step 1 (tick 480) — compare it against a 4-beat strip
    r.session.set_bars(1).unwrap();
    r.session.set_resolution(Grid::Eighth).unwrap();
    r.session.clear_loop_strip().unwrap();
    r.session.toggle_step(1, 1).unwrap();
    let b = r.session.save_loop("B").unwrap();
    r.session.set_resolution(Grid::Sixteenth).unwrap();
    let before = r.session.project().clone();
    assert!(r.session.compare_target().is_none());
    assert!(!r.session.compare_lit(0, 0, 4));
    r.session.set_compare(Some(a)).unwrap();
    assert!(r.session.compare_lit(0, 0, 4), "A's hit on step 0 shows on the strip's step 0");
    assert!(!r.session.compare_lit(0, 1, 4));
    assert!(!r.session.compare_lit(1, 0, 4));
    assert_eq!(r.session.compare_pads(), vec![0]);
    // another division: B is on 1/8 (2 a beat), its hit at tick 480 is the strip's 1/16 cell 2 and B's own cell 1
    r.session.set_compare(Some(b)).unwrap();
    assert!(r.session.compare_lit(1, 2, 4));
    assert!(!r.session.compare_lit(1, 1, 4));
    assert!(r.session.compare_lit(1, 1, 2), "in B's own division it is cell 1");
    assert_eq!(r.session.compare_cells(), Some((8, 2)));
    // a longer strip repeats the shorter loop
    r.session.set_bars(2).unwrap();
    assert!(r.session.compare_lit(1, 2 + 16, 4), "tiled into the second bar");
    assert_eq!(r.session.compare_cells(), Some((16, 2)));
    r.session.set_bars(1).unwrap();
    let stripped = r.session.project().clone();
    // nothing was edited or placed, and the choice is not an undo step
    r.session.set_compare(Some(empty)).unwrap();
    r.session.set_compare_separate(true);
    assert!(r.session.compare_separate());
    assert_eq!(r.session.project(), &stripped);
    assert_eq!(before.arrangement, stripped.arrangement);
    // a loop that leaves the bank ends the comparison
    r.session.delete_saved(empty).unwrap();
    assert!(r.session.compare_target().is_none());
    assert!(r.session.set_compare(Some(empty)).is_err());
    r.session.set_compare(None).unwrap();
}

#[test]
fn the_arrangement_division_snaps_clip_moves_and_is_saved_and_undone() {
    use drummachine_core::model::BAR_TICKS;
    let mut r = rig(false);
    let one = r.session.save_loop("One").unwrap();
    let i = r.session.arrange_saved(one).unwrap();
    assert_eq!(r.session.arrangement_division(), 1);
    // whole bars: a drop a third of the way into bar 2 lands on a bar line
    r.session.move_clip_to(i, BAR_TICKS + BAR_TICKS / 3).unwrap();
    assert_eq!(r.session.clip_blocks()[0].at, BAR_TICKS);
    r.session.set_arrangement_division(16).unwrap();
    assert!(r.session.set_arrangement_division(7).is_err());
    r.session.move_clip_to(i, BAR_TICKS + BAR_TICKS / 16 * 3 + 20).unwrap();
    let b = &r.session.clip_blocks()[0];
    assert_eq!((b.at, b.bar, b.bars, b.len), (BAR_TICKS + BAR_TICKS / 16 * 3, 1, 1, BAR_TICKS));
    assert!(r.session.message().unwrap().contains("bar 2 + 3/16 of a bar"), "{:?}", r.session.message());
    r.session.nudge_clip_steps(i, -1).unwrap();
    assert_eq!(r.session.clip_blocks()[0].at, BAR_TICKS + BAR_TICKS / 16 * 2);
    r.session.nudge_clip_steps(i, -1000).unwrap();
    assert_eq!(r.session.clip_blocks()[0].at, 0, "stops at the start");
    // the arrangement plays the offset clip: its hits sit that many ticks later and the length covers it
    r.session.move_clip_to(i, BAR_TICKS / 16 * 4).unwrap();
    assert_eq!(r.session.arrangement_bars(), 2);
    // the division is part of the project: saved, restored by Undo
    let json = drummachine_core::file::to_json(r.session.project()).unwrap();
    let back = drummachine_core::file::from_json(&json).unwrap();
    assert_eq!(back.arrangement, r.session.project().arrangement);
    assert_eq!(back.arrangement.steps_per_bar, 16);
    r.session.set_arrangement_division(8).unwrap();
    assert_eq!(r.session.arrangement_division(), 8);
    r.session.undo();
    assert_eq!(r.session.arrangement_division(), 16, "Undo takes the division back too");
    // repeats keep a clip's fractional offset
    let j = {
        r.session.move_clip_to(i, 0).unwrap();
        r.session.set_arrangement_division(16).unwrap();
        r.session.move_clip_to(i, BAR_TICKS / 16 * 4).unwrap();
        i
    };
    assert_eq!(r.session.repeat_clip(j, 2).unwrap(), 2);
    let ats: Vec<u64> = r.session.clip_blocks().iter().map(|c| c.at).collect();
    assert_eq!(ats, vec![BAR_TICKS / 4, BAR_TICKS + BAR_TICKS / 4, 2 * BAR_TICKS + BAR_TICKS / 4]);
}

#[test]
fn the_arrangement_loop_range_and_seek_snap_to_the_division_and_its_fields_take_fractions() {
    use drummachine_core::model::BAR_TICKS;
    let mut r = four_bar_arrangement();
    // whole bars: a range drawn off the beat snaps to a beat, and seeking snaps to a beat
    r.session.set_loop_range_ticks(BAR_TICKS + 100, 2 * BAR_TICKS + 500).unwrap();
    assert_eq!(r.session.loop_range().unwrap().start, BAR_TICKS);
    r.session.set_arrangement_division(16).unwrap();
    let step = BAR_TICKS / 16;
    r.session.set_loop_range_ticks(BAR_TICKS + 3 * step + 10, 2 * BAR_TICKS + 5 * step).unwrap();
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start, range.end), (BAR_TICKS + 3 * step, 2 * BAR_TICKS + 5 * step));
    assert_eq!(r.session.field_text(crate::session::Field::LoopStart).as_deref(), Some("2 + 3/16"));
    assert_eq!(r.session.field_text(crate::session::Field::LoopEnd).as_deref(), Some("3 + 5/16"));
    assert!(r.session.message().unwrap().contains("bar 2 + 3/16 to bar 3 + 5/16"), "{:?}", r.session.message());
    // typed the way a clip position reads, or bar.beat, or "bar N, beat B"
    assert!(r.session.apply_typed(crate::session::Field::LoopStart, "bar 1 + 9/16 of a bar"));
    assert_eq!(r.session.loop_range().unwrap().start, 9 * step);
    assert!(r.session.apply_typed(crate::session::Field::LoopEnd, "bar 3, beat 2"));
    assert_eq!(r.session.loop_range().unwrap().end, 2 * BAR_TICKS + 960);
    assert!(r.session.apply_typed(crate::session::Field::LoopStart, "1.2"));
    assert_eq!(r.session.loop_range().unwrap().start, 960);
    assert!(r.session.type_loop_start("1 + 1/7").is_err(), "a fraction off the tick grid is refused");
    assert!(r.session.type_loop_start("1 + 3/2").is_err());
    // a fractional range is saved exactly; an older build still reads its beats
    let json = drummachine_core::file::to_json(r.session.project()).unwrap();
    let back = drummachine_core::file::from_json(&json).unwrap();
    assert_eq!(back.arrangement_loop, r.session.project().arrangement_loop);
    // seeking snaps to a sixteenth of a bar (a quarter of a beat) instead of a beat
    r.session.toggle_loop_range().unwrap();
    r.session.seek_beats(1.3);
    r.block(256);
    assert!((r.session.playhead_beats().unwrap() - 1.25).abs() < 1e-6, "{:?}", r.session.playhead_beats());
}

#[test]
fn the_loop_range_and_clip_moves_snap_to_sixty_fourths_and_triplets_and_the_drag_step_follows() {
    use drummachine_core::model::BAR_TICKS;
    let mut r = four_bar_arrangement();
    r.session.set_view(View::Arrangement).unwrap();
    // whole bars: a drag on the arrangement's loop bar goes by bars, by beats with Alt; the other rulers the same
    assert_eq!((r.session.loop_range_drag_step(true, false), r.session.loop_range_drag_step(true, true)), (BAR_TICKS, 960));
    assert_eq!((r.session.loop_range_drag_step(false, false), r.session.loop_range_drag_step(false, true)), (BAR_TICKS, 960));
    // 1/64: a step is 60 ticks, for a drag with or without Alt; other rulers keep their bars and beats
    r.session.set_arrangement_division(64).unwrap();
    assert_eq!((r.session.loop_range_drag_step(true, false), r.session.loop_range_drag_step(true, true)), (60, 60));
    assert_eq!(r.session.loop_range_drag_step(false, false), BAR_TICKS);
    r.session.set_loop_range_ticks(BAR_TICKS + 61, BAR_TICKS + 3 * 60 + 29).unwrap();
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start, range.end), (BAR_TICKS + 60, BAR_TICKS + 180));
    assert_eq!(r.session.field_text(crate::session::Field::LoopStart).as_deref(), Some("2 + 1/64"));
    assert_eq!(r.session.field_text(crate::session::Field::LoopEnd).as_deref(), Some("2 + 3/64"));
    // a range is at least one step: a click's two ends meeting make one 1/64
    r.session.set_loop_range_ticks(5 * 60, 5 * 60).unwrap();
    assert_eq!(r.session.loop_range().map(|r| (r.start, r.end)), Some((300, 360)));
    // triplets: 1/8T is 12 steps a bar (320 ticks), 1/16T 24 (160)
    r.session.set_arrangement_division(12).unwrap();
    assert_eq!(r.session.loop_range_drag_step(true, false), 320);
    r.session.set_loop_range_ticks(BAR_TICKS + 200, 2 * BAR_TICKS - 100).unwrap();
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start, range.end), (BAR_TICKS + 320, 2 * BAR_TICKS));
    r.session.set_arrangement_division(24).unwrap();
    assert_eq!(r.session.loop_range_drag_step(true, false), 160);
    r.session.set_loop_range_ticks(BAR_TICKS + 170, BAR_TICKS + 500).unwrap();
    let range = r.session.loop_range().unwrap();
    assert_eq!((range.start, range.end), (BAR_TICKS + 160, BAR_TICKS + 480));
    assert!(r.session.message().unwrap().contains("bar 2 + 1/24 to bar 2 + 1/8"), "{:?}", r.session.message());
    // clips move to the same steps (what the phone's drag sends is a raw tick), and nudge by steps of the division
    r.session.move_clip_to(1, 2 * BAR_TICKS + 170).unwrap();
    assert_eq!(r.session.project().arrangement.clips[1].at, 2 * BAR_TICKS + 160);
    r.session.set_arrangement_division(64).unwrap();
    r.session.move_clip_to(1, 2 * BAR_TICKS + 89).unwrap();
    assert_eq!(r.session.project().arrangement.clips[1].at, 2 * BAR_TICKS + 60);
    r.session.nudge_clip_steps(1, 3).unwrap();
    assert_eq!(r.session.project().arrangement.clips[1].at, 2 * BAR_TICKS + 240);
    r.session.nudge_clip_steps(1, -1000).unwrap();
    assert_eq!(r.session.project().arrangement.clips[1].at, 0);
}

#[test]
fn the_arrangements_loop_range_is_set_dragged_cleared_and_toggled_from_any_view() {
    use drummachine_core::model::BAR_TICKS;
    let mut r = four_bar_arrangement();
    // the phone shows the arrangement lane whatever view plays: the loop view here
    r.session.set_view(View::Loop).unwrap();
    assert!(r.session.loop_range().is_none());
    assert!(r.session.arrangement_loop_range().is_unset());
    r.session.set_arrangement_division(12).unwrap();
    // a preview snaps the way a set does and reads the way the Loop message reads, changing nothing
    let (a, b, text) = r.session.arrangement_loop_preview(BAR_TICKS + 340, BAR_TICKS + 700);
    assert_eq!((a, b), (BAR_TICKS + 320, BAR_TICKS + 640));
    assert_eq!(text, "Loop bar 2 + 1/12 to bar 2 + 1/6");
    assert!(r.session.arrangement_loop_range().is_unset());
    // dragged out the other way round, and no shorter than a step
    assert_eq!(r.session.arrangement_loop_preview(BAR_TICKS + 700, BAR_TICKS + 340).0, a);
    assert_eq!(r.session.arrangement_loop_preview(BAR_TICKS, BAR_TICKS).1, BAR_TICKS + 320);
    // set (one Undo, on), 1/64 steps and then triplets
    r.session.set_arrangement_division(64).unwrap();
    r.session.set_arrangement_loop_ticks(BAR_TICKS + 61, BAR_TICKS + 3 * 60 + 29).unwrap();
    let range = r.session.arrangement_loop_range();
    assert_eq!((range.start, range.end, range.on), (BAR_TICKS + 60, BAR_TICKS + 180, true));
    assert_eq!(r.session.project().timeline_loop, drummachine_core::model::LoopRange::default(), "the song's range is not touched");
    r.session.set_arrangement_division(12).unwrap();
    r.session.set_arrangement_loop_ticks(BAR_TICKS + 320, 2 * BAR_TICKS).unwrap();
    assert!(r.session.message().unwrap().contains("Loop bar 2 + 1/12 to bar 3"), "{:?}", r.session.message());
    // toggle keeps the range
    r.session.toggle_arrangement_loop().unwrap();
    let range = r.session.arrangement_loop_range();
    assert_eq!((range.start, range.end, range.on), (BAR_TICKS + 320, 2 * BAR_TICKS, false));
    assert_eq!(r.session.message(), Some("Loop off"));
    r.session.toggle_arrangement_loop().unwrap();
    assert!(r.session.arrangement_loop_range().on);
    // clear (one Undo) takes it away, and Undo brings it back
    r.session.clear_arrangement_loop().unwrap();
    assert!(r.session.arrangement_loop_range().is_unset());
    assert_eq!(r.session.message(), Some("Cleared the loop range"));
    r.session.clear_arrangement_loop().unwrap();
    assert_eq!(r.session.message(), Some("There is no loop range to clear"));
    assert!(r.session.undo());
    assert_eq!(r.session.arrangement_loop_range().end, 2 * BAR_TICKS);
    // with none set, a toggle makes one four bars long from the playhead's bar
    r.session.clear_arrangement_loop().unwrap();
    r.session.toggle_arrangement_loop().unwrap();
    let range = r.session.arrangement_loop_range();
    assert_eq!((range.start, range.end, range.on), (0, 4 * BAR_TICKS, true));
    // in the arrangement view the view-based calls agree, and clear works there too
    r.session.set_view(View::Arrangement).unwrap();
    r.session.clear_loop_range().unwrap();
    assert!(r.session.arrangement_loop_range().is_unset());
}

#[test]
fn the_arrangement_header_length_is_exact() {
    let mut r = marked_bars(1);
    r.session.set_resolution(Grid::SixtyFourth).unwrap();
    assert_eq!(r.session.arrangement_length_text(), "empty");
    let bar = r.session.save_loop("Bar").unwrap();
    assert!(r.session.pick_steps(8, 10));
    let short = r.session.save_step_section("").unwrap();
    r.session.arrange_saved(short).unwrap();
    assert_eq!(r.session.arrangement_length_text(), "3 \u{d7} 1/64");
    r.session.clear_arrangement().unwrap();
    r.session.arrange_saved(bar).unwrap();
    assert_eq!(r.session.arrangement_length_text(), "1 bar");
    r.session.arrange_saved(short).unwrap();
    assert_eq!(r.session.arrangement_length_text(), "1 bar + 3 \u{d7} 1/64");
    assert_eq!((r.session.arrangement_bars(), r.session.arrangement_ticks()), (2, 3840 + 180));
    r.session.arrange_saved(bar).unwrap();
    assert_eq!(r.session.arrangement_length_text(), "2 bars + 3 \u{d7} 1/64");
}

#[test]
fn lane_zoom_is_remembered_for_each_project() {
    let mut r = rig(false);
    assert_eq!((r.session.lane_zoom(false), r.session.lane_zoom(true)), (1.0, 1.0));
    r.session.set_lane_zoom(false, 3.0);
    r.session.set_lane_zoom(true, 100.0);
    assert_eq!((r.session.lane_zoom(false), r.session.lane_zoom(true)), (3.0, crate::layout::ZOOM_RANGE.1));
    let z = r.session.settings().project_zoom.values().next().copied().unwrap();
    assert_eq!(z.arrangement, 3.0);
    // the arrangement zooms in much further than the timeline (a 1/64 clip has to be big enough to grab), and out to half
    r.session.set_lane_zoom(false, 1000.0);
    assert_eq!(r.session.lane_zoom(false), crate::layout::ARRANGEMENT_ZOOM_RANGE.1);
    r.session.set_lane_zoom(false, 0.0001);
    assert_eq!(r.session.lane_zoom(false), crate::layout::ARRANGEMENT_ZOOM_RANGE.0);
    r.session.set_lane_zoom(false, 3.0);
    let json = serde_json_free_roundtrip(r.session.settings());
    assert_eq!(json.project_zoom, r.session.settings().project_zoom);
}

fn serde_json_free_roundtrip(s: &drummachine_core::settings::Settings) -> drummachine_core::settings::Settings {
    drummachine_core::settings::Settings::from_json(&s.to_json().unwrap()).unwrap()
}
