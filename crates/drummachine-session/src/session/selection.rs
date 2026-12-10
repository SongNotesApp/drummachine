//! Pass selection (R2a): a recorded pass picked on the timeline plays alone (soloed, looped over its own length, muted or not) and its
//! hits show on the loop strip. A click on a strip cell then toggles that hit in the pass itself (the step loop is untouched), undoably.
//! The selection belongs to this window, like the view: it is not saved, not undone and not sent to collaborators.

use super::Session;
use drummachine_core::CoreError;
use drummachine_core::model::PassId;

impl Session {
    /// The selected pass, if any (one that still exists).
    pub fn selected_pass(&self) -> Option<PassId> {
        self.selected.filter(|id| self.project.pass(*id).is_some())
    }

    /// Selects `id` (or clears the selection with None; selecting the selected pass again clears it too). The selected pass plays
    /// alone; with none, what the view picks plays again. Refused while recording, so a recording never changes what it builds on.
    pub fn select_pass(&mut self, id: Option<PassId>) -> bool {
        let id = if id.is_some() && id == self.selected_pass() { None } else { id };
        if id == self.selected_pass() {
            return true;
        }
        if self.rec.is_some() {
            self.message = Some("Stop the recording before selecting a pass".into());
            return false;
        }
        let Some(id) = id else {
            self.selected = None;
            let r = self.resync();
            if self.note(r) {
                self.message = Some("No pass selected: the loop strip is the step loop again".into());
            }
            return true;
        };
        if self.project.pass(id).is_none() {
            self.message = Some(format!("There is no pass {}", id.0));
            return false;
        }
        let old = self.selected.replace(id);
        if let Err(e) = self.resync() {
            self.selected = old;
            self.message = Some(e.to_string());
            return false;
        }
        let n = self.pass_number(id).unwrap_or(0);
        self.message = Some(format!("Pass {n} selected: it plays alone and its hits show on the loop strip"));
        true
    }

    /// Where `id` is on the timeline, counting from 1 (the number the timeline shows).
    pub fn pass_number(&self, id: PassId) -> Option<usize> {
        self.project.timeline.passes.iter().position(|p| p.pass == id).map(|i| i + 1)
    }

    /// How many cells the loop strip shows: the selected pass's length on the loop's grid, else the step loop's steps.
    pub fn strip_steps(&self) -> u32 {
        let loop_ = &self.project.loop_;
        match self.selected_pass().and_then(|id| self.project.pass(id)) {
            Some(p) => u32::try_from(p.length.div_ceil(loop_.ticks_per_step().max(1))).unwrap_or(u32::MAX),
            None => loop_.steps(),
        }
    }

    /// The loop strip's exact length in beats (the selected pass's, else the loop's): 0.0625 for one 1/64 step.
    pub fn strip_length_beats(&self) -> f64 {
        let ticks = match self.selected_pass().and_then(|id| self.project.pass(id)) {
            Some(p) => p.length,
            None => self.project.loop_.length,
        };
        ticks as f64 / f64::from(drummachine_core::TICKS_PER_BEAT)
    }

    /// The beats the loop strip spans (the selected pass's, else the loop's), a part beat counted as one.
    pub fn strip_beats(&self) -> u32 {
        match self.selected_pass().and_then(|id| self.project.pass(id)) {
            Some(p) => u32::from(p.beats()),
            None => u32::from(self.project.loop_.beats()),
        }
    }

    /// Whether the loop strip's cell is lit: a step of the loop, or, with a pass selected, any of its hits for that pad in that
    /// cell (hits off the grid light the cell they fall in).
    pub fn strip_is_on(&self, pad: usize, step: u32) -> bool {
        let Some(p) = self.selected_pass().and_then(|id| self.project.pass(id)) else { return self.step_is_on(pad, step) };
        let Some(key) = self.key_at(pad) else { return false };
        let per = self.project.loop_.ticks_per_step().max(1);
        p.hits.iter().any(|h| h.key == key && h.at / per == u64::from(step))
    }

    /// A click on a loop strip cell: toggles the step of the loop, or with a pass selected toggles that hit in the pass (Undo takes
    /// either back; the pass and the loop stay apart).
    pub fn click_strip(&mut self, pad: usize, step: u32) -> bool {
        let Some(id) = self.selected_pass() else {
            let r = self.toggle_step(pad, step);
            return self.note(r);
        };
        let n = self.pass_number(id).unwrap_or(0);
        let r = self.edit("the pass edit", |s| {
            let key = s.key_at(pad).ok_or_else(|| CoreError::Invalid(format!("there is no pad {}", pad + 1)))?;
            s.project.toggle_pass_step(id, key, step)
        });
        match r {
            Ok(on) => {
                self.message = Some(format!("Pass {n}: {} hit at step {} of pad {}", if on { "added a" } else { "removed the" }, step + 1, pad + 1));
                true
            }
            Err(_) => false,
        }
    }
}
