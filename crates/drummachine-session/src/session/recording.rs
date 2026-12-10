//! Arming and recording passes.
//!
//! Record arms the loop. Recording starts on the next loop start (or at once when play starts from the beginning while armed) and runs
//! one trip around the loop; at the loop's end the recorded hits become a pass, and while still armed the next pass begins at once, built
//! on the one just made (overdub). Disarm lets the pass in progress finish. A trip with no presses makes no pass.
//!
//! Your own press always sounds at its real time (it goes to the engine at once). Its snapped hit is in the new pass, which plays from the
//! next trip around the loop.

use super::{Session, View};
use drummachine_core::Hit;
use drummachine_core::hotkeys::PadEvent;
use drummachine_core::record::Recorder;

/// Where recording stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecState {
    Off,
    /// Armed, waiting for the next loop start.
    Armed,
    /// Recording the current trip around the loop.
    Recording,
    /// Disarmed while recording: the pass ends at the loop's end.
    Finishing,
}

pub(super) struct Active {
    recorder: Recorder,
    /// The loop's length in ticks when the recording began.
    length: u64,
    /// Saved loops put into this recording (R2b), already in the recorder: they play from now on with the base.
    pub(super) injected: Vec<Hit>,
}

impl Active {
    pub(super) fn recorder_ticks(&self) -> u64 {
        self.recorder.loop_ticks()
    }

    /// What plays while saved loops are being put in: the base and every injected hit.
    pub(super) fn playing(&self) -> Option<(Vec<Hit>, u64)> {
        if self.injected.is_empty() {
            return None;
        }
        let mut hits: Vec<Hit> = self.recorder.base().iter().chain(&self.injected).copied().collect();
        hits.sort_by_key(|h| (h.at, h.key));
        hits.dedup_by(|a, b| a.at == b.at && a.key == b.key);
        Some((hits, self.length))
    }

    pub(super) fn inject(&mut self, mut hits: Vec<Hit>) {
        let end = self.recorder.loop_ticks();
        hits.retain(|h| h.at < end);
        self.recorder.add(&hits);
        self.injected.extend(hits);
    }
}

impl Session {
    pub fn rec_state(&self) -> RecState {
        match (self.rec.is_some(), self.armed) {
            (true, true) => RecState::Recording,
            (true, false) => RecState::Finishing,
            (false, true) => RecState::Armed,
            (false, false) => RecState::Off,
        }
    }

    pub fn is_armed(&self) -> bool {
        self.armed
    }

    /// Arms or disarms recording.
    pub fn toggle_arm(&mut self) {
        if !self.armed && self.refused().is_some() {
            return;
        }
        self.armed = !self.armed;
        // a run of the backing track under the loop would make the loop as long as the run: armed, it repeats instead
        if self.under_loop().is_some() && !self.loop_backing_repeat {
            let r = self.resync();
            self.note(r);
        }
        if self.armed && self.playing && self.at_start && self.rec.is_none() {
            self.start_recording();
        }
        self.message = Some(if self.armed { "Recording starts at the next loop start".into() } else { "Record off".into() });
    }

    /// Ends a recording at once and throws it away (a tempo or loop change makes it meaningless), and disarms.
    pub(super) fn discard_recording(&mut self) {
        self.rec = None;
        self.armed = false;
    }

    pub(super) fn start_recording(&mut self) {
        // (select_pass refuses while recording; a selection made before arming ends when the recording starts)
        if self.selected.take().is_some()
            && let Err(e) = self.resync()
        {
            self.message = Some(e.to_string());
            self.armed = false;
            return;
        }
        // Recording builds on the newest pass if there is one, else the step loop; the song view is not a loop of its own.
        if matches!(self.view, View::Song | View::Arrangement) {
            self.view = if self.project.last_pass().is_some() { View::Pass } else { View::Loop };
            if let Err(e) = self.resync() {
                self.message = Some(e.to_string());
                self.armed = false;
                return;
            }
        }
        let (length, base) = match self.view {
            View::Pass => match self.project.last_pass() {
                Some(p) => (
                    self.project.loop_.length,
                    drummachine_core::extend_last_bar(&p.hits, p.ticks(), self.project.loop_.ticks(), drummachine_core::model::BAR_TICKS),
                ),
                None => (self.project.loop_.length, self.project.loop_.hits.clone()),
            },
            _ => (self.project.loop_.length, self.project.loop_.hits.clone()),
        };
        let loop_ticks = self.live.loop_size().1;
        if loop_ticks == 0 {
            return;
        }
        let recorder = Recorder::new(self.settings.record.mode, base, loop_ticks, self.project.quantize);
        self.rec = Some(Active { recorder, length, injected: Vec::new() });
        // a saved loop clicked in at the very end of the last trip starts this one
        if let Some(id) = self.pending_saved.take() {
            self.put_in(id, 0);
        }
    }

    /// A pad press or release while a recording runs.
    pub(super) fn record_event(&mut self, event: PadEvent) {
        if self.rec.is_none() {
            return;
        }
        let latency = (self.settings.record.latency_ms * f64::from(self.live.timing().sample_rate) / 1000.0).round() as i64;
        let now = (self.clock)(&self.live);
        let Some(pos) = self.live.position_at(now, latency) else { return };
        let (pad, down) = match event {
            PadEvent::Press(p) => (p, true),
            PadEvent::Release(p) => (p, false),
            PadEvent::Panic => return,
        };
        let Some(key) = self.live.key_of(pad) else { return };
        if down && !self.live.pad_sounds(pad) {
            return; // a pad with no sound records nothing
        }
        let gate = self.project.key(key).is_some_and(|k| k.trigger == drummachine_core::Trigger::Gate);
        if let Some(active) = self.rec.as_mut() {
            if down {
                active.recorder.press(key, pos.tick, gate);
            } else {
                active.recorder.release(key, pos.tick);
            }
        }
    }

    /// The loop wrapped: end the pass in progress and, while armed, begin the next.
    pub(super) fn on_wrap(&mut self) {
        if let Some(active) = self.rec.take() {
            self.finish_recording(active);
        }
        if self.armed && self.rec.is_none() {
            self.start_recording();
        }
    }

    /// Turns a finished recording into a pass at the end of the timeline and plays it from now on. A trip with no presses is dropped.
    pub(super) fn finish_recording(&mut self, active: Active) {
        if active.recorder.recorded() == 0 {
            return;
        }
        let hits = active.recorder.finish();
        self.checkpoint("the recorded pass");
        let id = self.project.append_pass(hits, active.length);
        self.dirty = true;
        self.view = View::Pass;
        self.message = Some(format!("Recorded pass {}", self.project.passes.iter().position(|p| p.id == id).map_or(0, |i| i + 1)));
        if let Err(e) = self.resync() {
            self.message = Some(e.to_string());
        }
    }
}
