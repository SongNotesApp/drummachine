//! A project through the live engine on a manual sink: the loop against the offline render, presses, hot keys and scene swaps.

mod common;

use drummachine_core::hotkeys::{HotkeyMap, HotkeyTracker, Modifiers, PadEvent, PadId};
use drummachine_core::render::{RenderSpec, Tail, Target, render};
use drummachine_core::{KeyId, Live, LiveEvent, MemoryStore, Project};
use weirdnet_audio_engine::{AudioSink, EngineOptions, ManualSink, SinkConfig, SinkHandle};
use weirdnet_audio_plugin::Registry;

struct Rig {
    live: Live,
    sink: ManualSink,
    _running: SinkHandle,
}

fn rig(project: &Project, store: &MemoryStore) -> Rig {
    let config = SinkConfig::new(common::RATE, 1);
    let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
    live.set_project(project, store, &Registry::with_builtins()).unwrap();
    let mut sink = ManualSink::new();
    let running = sink.start(config, audio.into_render()).unwrap();
    Rig { live, sink, _running: running }
}

impl Rig {
    fn render(&mut self, frames: usize) -> Vec<f32> {
        self.sink.render_block(frames).unwrap().to_vec()
    }

    fn events(&self) -> Vec<LiveEvent> {
        let mut v = Vec::new();
        self.live.poll(&mut v);
        v
    }
}

#[test]
fn the_loop_played_live_is_the_offline_render_sample_for_sample() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let offline =
        render(&project, &store, &Registry::with_builtins(), &RenderSpec::new(common::RATE, 1), &Target::Loop { repeats: 4 }, Tail::Keep).unwrap();
    for block in [97usize, 512, 1000, 4096] {
        let mut r = rig(&project, &store);
        r.live.play();
        let mut got = Vec::new();
        while got.len() < 3 * 16_000 {
            got.extend(r.render(block.min(3 * 16_000 - got.len())));
        }
        assert_eq!(got, offline.samples()[..3 * 16_000], "block {block}");
    }
}

#[test]
fn a_pad_press_sounds_in_the_next_block_while_the_transport_is_stopped() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let mut r = rig(&project, &store);
    assert!(r.render(64).iter().all(|s| *s == 0.0), "stopped and silent");
    r.live.pad_event(PadEvent::Press(PadId(0)));
    let block = r.render(64);
    assert!(block[0] != 0.0, "the kick starts on the first frame of the block");
    assert_eq!(r.events(), vec![LiveEvent::KeyStarted(KeyId(0))]);
    assert_eq!(r.live.timing().transport_frame, 0, "the loop did not move");
}

#[test]
fn hot_keys_drive_pads_and_a_gate_pad_stops_when_its_key_goes_up() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let mut r = rig(&project, &store);
    let mut tracker = HotkeyTracker::new(HotkeyMap::default_qwerty(4));
    let mut events = Vec::new();
    let pad4_key = tracker.map().key_of(PadId(3)).unwrap().to_string();
    tracker.key_down(&pad4_key, Modifiers::NONE, false, &mut events);
    tracker.key_down(&pad4_key, Modifiers::NONE, true, &mut events); // auto-repeat: ignored
    assert_eq!(events, vec![PadEvent::Press(PadId(3))]);
    for e in events.drain(..) {
        r.live.pad_event(e);
    }
    let held = r.render(400);
    assert!(held.iter().all(|s| s.abs() > 0.2), "the gated pad holds while its key is down");
    tracker.key_up(&pad4_key, Modifiers::NONE, &mut events);
    for e in events.drain(..) {
        r.live.pad_event(e);
    }
    let fade = r.render(200);
    assert!(fade[0].abs() > 0.2 && fade[100..].iter().all(|s| *s == 0.0), "it fades over the 5 ms release (80 frames) and stops");
    let ended = r.events();
    assert!(ended.contains(&LiveEvent::KeyEnded(KeyId(3))));
}

#[test]
fn a_one_shot_ignores_its_key_up_and_escape_stops_everything() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let mut r = rig(&project, &store);
    r.live.pad_event(PadEvent::Press(PadId(0)));
    r.live.pad_event(PadEvent::Release(PadId(0)));
    assert!(r.render(2000).iter().skip(1500).any(|s| *s != 0.0), "the kick (2400 frames) plays on");
    r.live.pad_event(PadEvent::Panic);
    assert!(r.render(100).iter().all(|s| *s == 0.0));
}

#[test]
fn changing_the_project_swaps_the_scene_at_a_block_and_keeps_the_place() {
    let mut store = MemoryStore::new();
    let mut project = common::demo_project(&mut store);
    let mut r = rig(&project, &store);
    r.live.play();
    r.render(1000);
    project.set_tempo(120.0).unwrap();
    r.live.set_project(&project, &store, &Registry::with_builtins()).unwrap();
    let block = r.render(1000);
    assert_eq!(r.live.timing().transport_frame, 1000, "the cursor stays where it was");
    // At 120 BPM the loop is 32000 frames; the hits at 240 BPM positions are gone, and the next kick is at frame 8000 of the loop.
    assert!(block.iter().take(10).any(|s| *s != 0.0), "the old kick (2400 frames, started at 0) still rings from the old scene");
    let mut again = Vec::new();
    r.live.poll(&mut again);
    assert!(r.live.engine().dropped_events() == 0);
}

#[test]
fn a_key_with_no_instrument_does_nothing() {
    let mut store = MemoryStore::new();
    let mut project = common::demo_project(&mut store);
    project.keys[1].instrument = None;
    let mut r = rig(&project, &store);
    assert!(!r.live.press(KeyId(1)));
    r.live.pad_event(PadEvent::Press(PadId(9))); // no such pad
    assert!(r.render(64).iter().all(|s| *s == 0.0));
    assert_eq!(r.live.key_of(PadId(2)), Some(KeyId(2)));
}

#[test]
fn a_project_that_breaks_a_rule_is_refused_and_the_old_one_keeps_playing() {
    let mut store = MemoryStore::new();
    let mut project = common::demo_project(&mut store);
    let mut r = rig(&project, &store);
    project.tempo.bpm = 1.0;
    assert!(r.live.set_project(&project, &store, &Registry::with_builtins()).is_err());
    r.live.pad_event(PadEvent::Press(PadId(0)));
    assert!(r.render(8)[0] != 0.0);
}
