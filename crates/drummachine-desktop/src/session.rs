//! The window's state without the window: a [`Live`] project, the hot key tracker, which pads are down and which are sounding.
//!
//! The GPUI view only forwards events here and draws what it reads, so everything that matters is testable with a manual sink.

use drummachine_core::hotkeys::{HotkeyMap, HotkeyTracker, Modifiers, PadEvent, PadId};
use drummachine_core::{KeyId, Live, LiveEvent, Project};
use std::collections::BTreeSet;

/// Presses whose time to the start of the audio block that applied them is measured (a bounded list).
const MAX_PENDING: usize = 16;

struct Pending {
    at_ns: u64,
}

/// One session of the drum machine window.
pub struct Session {
    live: Live,
    tracker: HotkeyTracker,
    project: Project,
    mouse_pad: Option<PadId>,
    sounding: BTreeSet<KeyId>,
    playing: bool,
    scratch: Vec<PadEvent>,
    events: Vec<LiveEvent>,
    probe: bool,
    pending: Vec<Pending>,
    samples: Vec<f64>,
}

impl Session {
    /// A session for `project`, already loaded into `live`. `probe` measures press-to-block time (see [`Session::take_latency_ms`]).
    pub fn new(live: Live, project: Project, probe: bool) -> Session {
        let map = HotkeyMap::default_qwerty(project.keys.len() as u16);
        Session {
            live,
            tracker: HotkeyTracker::new(map),
            project,
            mouse_pad: None,
            sounding: BTreeSet::new(),
            playing: false,
            scratch: Vec::new(),
            events: Vec::new(),
            probe,
            pending: Vec::new(),
            samples: Vec::new(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn pad_count(&self) -> usize {
        self.project.keys.len()
    }

    /// The label drawn on pad `i`.
    pub fn pad_label(&self, i: usize) -> &str {
        self.project.keys.get(i).map_or("", |k| k.label.as_str())
    }

    /// The hot key bound to pad `i`, as it is drawn on the pad.
    pub fn pad_key(&self, i: usize) -> Option<&str> {
        self.tracker.map().key_of(PadId(i as u16))
    }

    /// Whether pad `i` is a gate pad.
    pub fn pad_is_gate(&self, i: usize) -> bool {
        self.project.keys.get(i).is_some_and(|k| k.trigger == drummachine_core::Trigger::Gate)
    }

    /// Whether pad `i` is drawn lit: held down by key or mouse, or its sound is playing.
    pub fn is_lit(&self, i: usize) -> bool {
        let pad = PadId(i as u16);
        self.tracker.is_held(pad) || self.mouse_pad == Some(pad) || self.live.key_of(pad).is_some_and(|k| self.sounding.contains(&k))
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn bpm(&self) -> f64 {
        self.project.tempo.bpm
    }

    pub fn live(&self) -> &Live {
        &self.live
    }

    fn dispatch(&mut self) {
        let mut events = std::mem::take(&mut self.scratch);
        for e in events.drain(..) {
            if self.probe && matches!(e, PadEvent::Press(_)) && self.pending.len() < MAX_PENDING {
                self.pending.push(Pending { at_ns: self.live.engine().now_ns() });
            }
            self.live.pad_event(e);
        }
        self.scratch = events;
    }

    /// A key went down. `is_held` is the platform's repeat flag (X11 never sets it; the tracker handles repeats itself).
    pub fn key_down(&mut self, key: &str, mods: Modifiers, is_held: bool) {
        if key == "space" && !mods.is_shortcut() {
            if !is_held {
                self.toggle_play();
            }
            return;
        }
        self.tracker.key_down(key, mods, is_held, &mut self.scratch);
        self.dispatch();
    }

    pub fn key_up(&mut self, key: &str, mods: Modifiers) {
        self.tracker.key_up(key, mods, &mut self.scratch);
        self.dispatch();
    }

    /// The modifier keys changed: held pads are released (the stuck-key rule).
    pub fn modifiers_changed(&mut self, mods: Modifiers) {
        self.tracker.modifiers_changed(mods, &mut self.scratch);
        self.dispatch();
    }

    /// The window lost focus: every held pad is released.
    pub fn focus_lost(&mut self) {
        self.tracker.focus_lost(&mut self.scratch);
        self.release_mouse();
        self.dispatch();
    }

    /// A mouse button went down on pad `i`.
    pub fn mouse_down(&mut self, i: usize) {
        if i >= self.pad_count() {
            return;
        }
        self.release_mouse();
        let pad = PadId(i as u16);
        self.mouse_pad = Some(pad);
        self.scratch.push(PadEvent::Press(pad));
        self.dispatch();
    }

    /// The mouse button went up anywhere.
    pub fn mouse_up(&mut self) {
        self.release_mouse();
        self.dispatch();
    }

    fn release_mouse(&mut self) {
        if let Some(pad) = self.mouse_pad.take() {
            self.scratch.push(PadEvent::Release(pad));
        }
    }

    pub fn toggle_play(&mut self) {
        if self.playing {
            self.live.pause();
        } else {
            self.live.play();
        }
        self.playing = !self.playing;
    }

    pub fn stop(&mut self) {
        self.live.stop();
        self.playing = false;
    }

    /// Reads what the audio thread reported. Returns whether anything drawn changed.
    pub fn poll(&mut self) -> bool {
        self.events.clear();
        self.live.poll(&mut self.events);
        let mut changed = false;
        for e in &self.events {
            match e {
                LiveEvent::KeyStarted(k) => changed |= self.sounding.insert(*k),
                LiveEvent::KeyEnded(k) => changed |= self.sounding.remove(k),
                LiveEvent::Rejected(_) => {}
            }
        }
        if self.probe && !self.pending.is_empty() {
            let t = self.live.timing();
            let rate = f64::from(t.sample_rate);
            let period_ns = (f64::from(t.block_frames) / rate * 1e9) as u64;
            // The first block that started after a press is the one that applied it, if it started within about a block of it.
            self.pending.retain(|p| {
                if t.callback_ns < p.at_ns {
                    return true;
                }
                let delta = t.callback_ns - p.at_ns;
                if delta <= period_ns + period_ns / 2 {
                    self.samples.push(delta as f64 / 1e6);
                }
                false
            });
        }
        changed
    }

    /// The press-to-block times measured since the last call, in milliseconds: from the press being handled to the start of the audio block
    /// that applied it. The device's own output latency comes after this.
    pub fn take_latency_ms(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drummachine_core::MemoryStore;
    use drummachine_core::starter::starter_project;
    use weirdnet_audio_engine::{AudioSink, EngineOptions, ManualSink, SinkConfig, SinkHandle};
    use weirdnet_audio_plugin::Registry;

    struct Rig {
        session: Session,
        sink: ManualSink,
        _running: SinkHandle,
    }

    fn rig(probe: bool) -> Rig {
        let mut store = MemoryStore::new();
        let project = starter_project(&mut store).unwrap();
        let config = SinkConfig::new(48_000, 2);
        let (mut live, audio) = Live::new(config, EngineOptions::default()).unwrap();
        live.set_project(&project, &store, &Registry::with_builtins()).unwrap();
        let mut sink = ManualSink::new();
        let running = sink.start(config, audio.into_render()).unwrap();
        Rig { session: Session::new(live, project, probe), sink, _running: running }
    }

    impl Rig {
        fn block(&mut self, frames: usize) -> f32 {
            let b = self.sink.render_block(frames).unwrap().to_vec();
            self.session.poll();
            b.iter().fold(0.0f32, |m, s| m.max(s.abs()))
        }
    }

    const NONE: Modifiers = Modifiers::NONE;

    #[test]
    fn the_starter_has_eight_pads_with_keys_and_labels() {
        let r = rig(false);
        assert_eq!(r.session.pad_count(), 8);
        assert_eq!(r.session.pad_key(0), Some("z"));
        assert!(!r.session.pad_label(0).is_empty());
        assert!(r.session.pad_is_gate(3));
        assert!(!r.session.pad_is_gate(0));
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
        assert!(r.session.pad_is_gate(3));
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
        assert!(!r.session.is_lit(3) || r.block(64) > 0.0);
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
        // The one voice was already reported by poll above; a second press would be a second start.
        assert!(ev.is_empty());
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
            r.session.key_down("z", NONE, false);
            r.session.key_up("z", NONE);
            r.block(256);
            r.block(256);
        }
        let ms = r.session.take_latency_ms();
        assert!(!ms.is_empty(), "samples were taken");
        assert!(ms.iter().all(|m| *m >= 0.0 && *m < 1000.0), "{ms:?}");
        assert!(r.session.take_latency_ms().is_empty(), "taken once");
    }
}
