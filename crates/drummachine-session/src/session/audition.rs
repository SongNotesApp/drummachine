//! Hearing a pad while its plugins are edited.
//!
//! A pad's sound is rendered through its plugin chain ahead of time, so a changed setting cannot reach a voice that is already
//! sounding: the new sound goes in with the next scene. So this retriggers: when a plugin on a pad is added, removed, moved,
//! bypassed or set, and the pad is held (by a key, the mouse, a finger, or [`Session::set_audition`]), the pad is released and
//! pressed again with the new sound, at most every [`RETRIGGER_MS`] while a slider is dragged (the last value always gets one).
//! A one-shot pad therefore sounds again at each change; a gate pad is held on. [`Session::set_audition`] holds a pad without a
//! hand on it, for the phone and for the desktop's Hold button. Typing a value does not let go of a held pad.

use super::Session;
use drummachine_core::hotkeys::PadEvent;
use drummachine_core::hotkeys::PadId;

/// The shortest time between two retriggers of a pad, so a dragged slider does not machine-gun it.
pub const RETRIGGER_MS: u64 = 100;

impl Session {
    /// Whether pad `pad` is held by a key, the mouse, a finger, or audition.
    pub fn is_held(&self, pad: usize) -> bool {
        let id = PadId(pad as u16);
        self.tracker.is_held(id) || self.mouse_pad == Some(id) || self.touched.contains(&id) || self.auditioning.contains(&id)
    }

    /// Whether pad `pad` is being held on by [`Session::set_audition`].
    pub fn is_auditioning(&self, pad: usize) -> bool {
        self.auditioning.contains(&PadId(pad as u16))
    }

    /// Holds pad `pad` down (or lets it go) so it sounds while its plugins are edited. Returns whether it is held now.
    pub fn set_audition(&mut self, pad: usize, on: bool) -> bool {
        if pad >= self.pad_count() {
            return false;
        }
        let id = PadId(pad as u16);
        if on && self.auditioning.insert(id) {
            self.scratch.push(PadEvent::Press(id));
            self.dispatch();
            let label = self.pad_label(pad);
            self.set_message(format!("Holding {label}: each change to its plugins plays it again"));
        } else if !on && self.auditioning.remove(&id) {
            self.scratch.push(PadEvent::Release(id));
            self.dispatch();
            let label = self.pad_label(pad);
            self.set_message(format!("Let go of {label}"));
        }
        self.auditioning.contains(&id)
    }

    /// Lets go of every audition hold (the window lost focus, or the app went to the background).
    pub fn release_audition(&mut self) {
        for id in std::mem::take(&mut self.auditioning) {
            self.scratch.push(PadEvent::Release(id));
        }
        self.dispatch();
    }

    /// A plugin on `pad` changed: if the pad is held, it is retriggered with the new sound (see the module docs).
    pub(super) fn plugin_changed(&mut self, pad: usize) {
        if self.is_held(pad) {
            self.retrigger_pad = Some(PadId(pad as u16));
        }
    }

    /// Sends a waiting retrigger once the pad's last one is old enough. Called from `poll`.
    pub(super) fn flush_retrigger(&mut self) {
        let Some(pad) = self.retrigger_pad else { return };
        let now = (self.clock)(&self.live);
        if self.last_retrigger.is_some_and(|t| now.saturating_sub(t) < RETRIGGER_MS * 1_000_000) {
            return;
        }
        self.retrigger_pad = None;
        if !self.is_held(usize::from(pad.0)) {
            return;
        }
        self.last_retrigger = Some(now);
        self.live.pad_event(PadEvent::Release(pad));
        self.live.pad_event(PadEvent::Press(pad));
    }
}
