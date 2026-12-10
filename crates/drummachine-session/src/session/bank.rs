//! The loop bank and the arrangement (R2b), as the window offers them. Saved loops are copies of the loop strip. A click on one
//! loads it onto the strip, or, while recording, puts it into the recording from the next bar on, mixed with what plays (it is
//! heard at once and kept in the pass). The arrangement lines saved loops up on bars and plays in the Arrangement view. Every
//! change is undoable, saved with the project and reaches live followers and collab members with it.

use super::{Session, View};
use drummachine_core::bank::{SavedId, SavedLoop};
use drummachine_core::model::BAR_TICKS;
use drummachine_core::time::Tick;
use drummachine_core::{CoreError, Hit};

/// One clip on the arrangement as the window draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipBlock {
    pub index: usize,
    pub saved: SavedId,
    pub name: String,
    /// The bar it starts in (from 0, whole or not) and how many bars it lasts, rounded up.
    pub bar: u16,
    pub bars: u16,
    /// Where it starts and how long it plays, in ticks: a clip may start on a fraction of a bar.
    pub at: Tick,
    pub len: Tick,
}

impl Session {
    /// The saved loops, in bank order.
    pub fn bank(&self) -> &[SavedLoop] {
        &self.project.bank
    }

    /// Saves the loop strip to the bank (an empty name gets "Loop N").
    pub fn save_loop(&mut self, name: &str) -> Result<SavedId, CoreError> {
        let id = self.edit("saving the loop", |s| s.project.save_loop(name))?;
        let name = self.saved_name(id);
        self.message = Some(format!("Saved \"{name}\" to the bank"));
        Ok(id)
    }

    pub fn rename_saved(&mut self, id: SavedId, name: &str) -> Result<(), CoreError> {
        self.edit("renaming the saved loop", |s| s.project.rename_saved(id, name))?;
        self.message = Some(format!("Renamed to \"{}\"", self.saved_name(id)));
        Ok(())
    }

    /// Removes a saved loop and its clips from the arrangement.
    pub fn delete_saved(&mut self, id: SavedId) -> Result<(), CoreError> {
        let name = self.saved_name(id);
        let clips = self.edit("removing the saved loop", |s| s.project.delete_saved(id))?;
        self.after_arrangement_change();
        self.message = Some(match clips {
            0 => format!("Removed \"{name}\" from the bank"),
            n => format!("Removed \"{name}\" from the bank and {n} clip{} from the arrangement", if n == 1 { "" } else { "s" }),
        });
        Ok(())
    }

    /// A click on a saved loop: while recording it goes into the recording from the next bar; otherwise it loads onto the strip.
    pub fn click_saved(&mut self, id: SavedId) -> Result<(), CoreError> {
        if self.project.saved(id).is_none() {
            return Err(CoreError::Invalid(format!("there is no saved loop {}", id.0)));
        }
        if self.rec.is_some() {
            return self.record_saved(id);
        }
        self.edit("loading the saved loop", |s| s.project.load_saved(id))?;
        self.message = Some(format!("Loaded \"{}\" onto the loop strip", self.saved_name(id)));
        Ok(())
    }

    /// Puts a saved loop into the recording in progress, from the next bar the listener hears. At the very end of a trip it starts
    /// the next one (while armed).
    fn record_saved(&mut self, id: SavedId) -> Result<(), CoreError> {
        if let Some(e) = self.refused() {
            return Err(e);
        }
        let loop_ticks = self.rec.as_ref().map(|a| a.recorder_ticks()).unwrap_or(0);
        let now = self.live.position_at((self.clock)(&self.live), 0).map(|p| p.tick).unwrap_or(0);
        let bar = now.div_ceil(BAR_TICKS) * BAR_TICKS;
        let name = self.saved_name(id);
        if bar >= loop_ticks {
            if self.armed {
                self.pending_saved = Some(id);
                self.message = Some(format!("\"{name}\" goes into the next pass from its start"));
            } else {
                self.message = Some(format!("Too late for this pass: \"{name}\" would start after its end"));
            }
            return Ok(());
        }
        self.put_in(id, bar);
        self.message = Some(format!("\"{name}\" goes into the recording from bar {}", bar / BAR_TICKS + 1));
        Ok(())
    }

    /// Adds saved loop `id`'s hits to the recording from tick `at` (cut at the loop's end) and plays them from now on.
    pub(super) fn put_in(&mut self, id: SavedId, at: u64) {
        let Some(saved) = self.project.saved(id) else { return };
        let hits: Vec<Hit> = saved.hits.iter().map(|h| drummachine_core::bank::shifted(h, at)).collect();
        if let Some(active) = self.rec.as_mut() {
            active.inject(hits);
        }
        if let Err(e) = self.resync() {
            self.message = Some(e.to_string());
        }
    }

    /// Places a saved loop on the arrangement after its last clip.
    pub fn arrange_saved(&mut self, id: SavedId) -> Result<usize, CoreError> {
        let index = self.edit("adding to the arrangement", |s| s.project.arrange(id, None))?;
        let at = self.project.arrangement.clips[index].at;
        self.message = Some(format!("\"{}\" is on the arrangement at {}", self.saved_name(id), clip_position_text(at)));
        Ok(index)
    }

    /// Moves clip `index` of the arrangement to start on `bar` (from 0). Moving it where it is changes nothing.
    pub fn move_clip(&mut self, index: usize, bar: u16) -> Result<(), CoreError> {
        self.move_clip_to(index, u64::from(bar) * BAR_TICKS)
    }

    /// Moves clip `index` to start `at` ticks in, snapped to the arrangement's division (the bar line when it is whole bars).
    pub fn move_clip_to(&mut self, index: usize, at: Tick) -> Result<(), CoreError> {
        let at = self.project.arrangement.snap(at);
        if self.project.arrangement.clips.get(index).is_some_and(|c| c.at == at) {
            return Ok(());
        }
        self.edit("moving the clip", |s| s.project.move_clip_to(index, at))?;
        self.message = Some(format!("Clip {} starts at {}", index + 1, clip_position_text(at)));
        Ok(())
    }

    /// The steps a bar is split into for placing clips: 1 is whole bars. Saved with the project.
    pub fn arrangement_division(&self) -> u16 {
        self.project.arrangement.steps_per_bar.max(1)
    }

    /// Sets the division of a bar the arrangement snaps clips (and the loop region and playhead) to. One Undo; clips stay put.
    pub fn set_arrangement_division(&mut self, steps_per_bar: u16) -> Result<(), CoreError> {
        if self.arrangement_division() == steps_per_bar {
            return Ok(());
        }
        self.edit("the arrangement division", |s| s.project.set_arrangement_division(steps_per_bar))?;
        self.message = Some(if steps_per_bar == 1 {
            "Arrangement snaps to whole bars".to_string()
        } else {
            format!("Arrangement snaps to 1/{steps_per_bar} of a bar")
        });
        Ok(())
    }

    /// The one step of the arrangement's division, in ticks.
    pub fn arrangement_step_ticks(&self) -> Tick {
        self.project.arrangement.step_ticks()
    }

    /// `at` snapped to the arrangement's division.
    pub fn snap_arrangement(&self, at: Tick) -> Tick {
        self.project.arrangement.snap(at)
    }

    /// Where clip `index` starts (ticks), how many bars it takes (a whole number of them) and the saved loop it plays.
    fn clip_span(&self, index: usize) -> Option<(Tick, Tick, drummachine_core::SavedId)> {
        let c = self.project.arrangement.clips.get(index)?;
        let len = self.project.saved(c.saved)?.ticks().max(1);
        Some((c.at, len, c.saved))
    }

    /// How many repeats of clip `index` fit straight after it (`forward`) or straight before it, up to `want`: they stop at the first
    /// bar another clip covers (and at bar 1 going back).
    pub fn clip_repeat_room(&self, index: usize, forward: bool, want: u32) -> u32 {
        let Some((bar, bars, _)) = self.clip_span(index) else { return 0 };
        let taken: Vec<(Tick, Tick)> =
            (0..self.project.arrangement.clips.len()).filter(|&i| i != index).filter_map(|i| self.clip_span(i).map(|(b, n, _)| (b, b + n))).collect();
        let mut n = 0;
        while n < want {
            let start = if forward {
                bar + u64::from(n + 1) * bars
            } else {
                match bar.checked_sub(u64::from(n + 1) * bars) {
                    Some(s) => s,
                    None => break,
                }
            };
            let end = start + bars;
            if end > u64::from(u16::MAX) * BAR_TICKS || taken.iter().any(|&(a, b)| start < b && a < end) {
                break;
            }
            n += 1;
        }
        n
    }

    /// Fills the bars after clip `index` (`count` > 0) or before it (`count` < 0) with repeats of its loop, whole loop lengths, as
    /// ordinary clips of their own (one Undo). They stop at the first bar another clip covers; the message says so. Returns how
    /// many were added.
    pub fn repeat_clip(&mut self, index: usize, count: i32) -> Result<u32, CoreError> {
        let Some((bar, bars, saved)) = self.clip_span(index) else { return Err(CoreError::Invalid(format!("there is no clip {}", index + 1))) };
        let want = count.unsigned_abs();
        let forward = count > 0;
        let n = self.clip_repeat_room(index, forward, want);
        if n == 0 {
            if want > 0 {
                self.message = Some(if forward { "No room after the clip: the next bar is taken" } else { "No room before the clip" }.into());
            }
            return Ok(0);
        }
        self.edit("repeating the clip", |s| {
            for k in 1..=n {
                let at = if forward { bar + u64::from(k) * bars } else { bar - u64::from(k) * bars };
                s.project.arrangement.clips.push(drummachine_core::Clip { saved, at });
            }
            Ok(())
        })?;
        self.after_arrangement_change();
        let name = self.saved_name(saved);
        let stopped = if n < want { ", stopped at a clip in the way" } else { "" };
        self.message = Some(format!("Repeated {name} {n} time{}{stopped}", if n == 1 { "" } else { "s" }));
        Ok(n)
    }

    pub fn remove_clip(&mut self, index: usize) -> Result<(), CoreError> {
        self.edit("removing the clip", |s| s.project.remove_clip(index))?;
        self.after_arrangement_change();
        self.message = Some(format!("Removed clip {} from the arrangement", index + 1));
        Ok(())
    }

    /// Removes every clip from the arrangement (one Undo). Followers receive the change.
    pub fn clear_arrangement(&mut self) -> Result<(), CoreError> {
        if self.project.arrangement.is_empty() {
            self.message = Some("The arrangement is already empty".into());
            return Ok(());
        }
        self.edit("clearing the arrangement", |s| {
            s.project.arrangement.clips.clear();
            Ok(())
        })?;
        self.after_arrangement_change();
        self.message = Some("Cleared the arrangement".into());
        Ok(())
    }

    /// Removes every saved loop and every clip on the arrangement (one Undo). Followers receive the change.
    pub fn clear_bank(&mut self) -> Result<(), CoreError> {
        if self.project.bank.is_empty() && self.project.arrangement.is_empty() {
            self.message = Some("The loop bank is already empty".into());
            return Ok(());
        }
        self.edit("clearing the loop bank", |s| {
            s.project.bank.clear();
            s.project.arrangement.clips.clear();
            Ok(())
        })?;
        self.after_arrangement_change();
        self.message = Some("Cleared the loop bank and the arrangement".into());
        Ok(())
    }

    /// Moves the saved loop `id` so it sits at index `to` in the bank (0 is first). One Undo. Clips keep their ids.
    pub fn move_saved(&mut self, id: SavedId, to: usize) -> Result<(), CoreError> {
        let from = self.project.bank.iter().position(|s| s.id == id);
        if from == Some(to.min(self.project.bank.len().saturating_sub(1))) {
            return Ok(());
        }
        let name = self.saved_name(id);
        self.edit("reordering the loop bank", |s| s.project.move_saved(id, to))?;
        self.message = Some(format!("Moved \"{name}\" in the bank"));
        Ok(())
    }

    /// The arrangement's clips, in the order they were placed.
    pub fn clip_blocks(&self) -> Vec<ClipBlock> {
        self.project
            .arrangement
            .clips
            .iter()
            .enumerate()
            .filter_map(|(index, c)| {
                let s = self.project.saved(c.saved)?;
                Some(ClipBlock { index, saved: c.saved, name: s.name.clone(), bar: c.bar(), bars: s.bars(), at: c.at, len: s.ticks() })
            })
            .collect()
    }

    /// Moves clip `index` by `bars` (left when negative), stopping at bar 1. There is no fixed end bar; the start is a u16.
    pub fn nudge_clip(&mut self, index: usize, bars: i32) -> Result<(), CoreError> {
        let Some(c) = self.project.arrangement.clips.get(index) else {
            return Err(CoreError::Invalid(format!("there is no clip {}", index + 1)));
        };
        let to = (i128::from(c.at) + i128::from(bars) * i128::from(BAR_TICKS)).clamp(0, i128::from(u16::MAX) * i128::from(BAR_TICKS));
        self.move_clip_to(index, to as Tick)
    }

    /// Moves clip `index` by `steps` of the division (left when negative), stopping at the start.
    pub fn nudge_clip_steps(&mut self, index: usize, steps: i32) -> Result<(), CoreError> {
        let Some(c) = self.project.arrangement.clips.get(index) else {
            return Err(CoreError::Invalid(format!("there is no clip {}", index + 1)));
        };
        let to =
            (i128::from(c.at) + i128::from(steps) * i128::from(self.arrangement_step_ticks())).clamp(0, i128::from(u16::MAX) * i128::from(BAR_TICKS));
        self.move_clip_to(index, to as Tick)
    }

    /// The arrangement's length in bars (0 when empty).
    pub fn arrangement_bars(&self) -> u32 {
        self.project.arrangement_bars()
    }

    /// The arrangement's exact length as words for its header: "2 bars", "2 bars + 3 \u{d7} 1/64", "1/16T", "empty".
    pub fn arrangement_length_text(&self) -> String {
        drummachine_core::model::bars_length_text(self.project.arrangement_ticks())
    }

    /// The arrangement's exact length in ticks (0 when empty).
    pub fn arrangement_ticks(&self) -> Tick {
        self.project.arrangement_ticks()
    }

    fn after_arrangement_change(&mut self) {
        if !self.arrangement_playable() && self.view == View::Arrangement {
            self.view = View::Loop;
            let r = self.resync();
            self.note(r);
        }
    }

    pub(super) fn saved_name(&self, id: SavedId) -> String {
        self.project.saved(id).map(|s| s.name.clone()).unwrap_or_default()
    }
}

/// "bar 3" on a bar line, "bar 3, beat 2" a beat in, else "bar 3 + 1/12" (a fraction of a bar, in the arrangement's own terms).
pub fn clip_position_text(at: Tick) -> String {
    let bar = at / BAR_TICKS + 1;
    let rest = at % BAR_TICKS;
    if rest == 0 {
        format!("bar {bar}")
    } else if rest.is_multiple_of(u64::from(drummachine_core::TICKS_PER_BEAT)) {
        format!("bar {bar}, beat {}", rest / u64::from(drummachine_core::TICKS_PER_BEAT) + 1)
    } else {
        let g = gcd(rest, BAR_TICKS);
        format!("bar {bar} + {}/{} of a bar", rest / g, BAR_TICKS / g)
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}
