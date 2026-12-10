//! The loop bank and the arrangement (R2b). The bank holds the session's saved loops: copies of the loop strip (its length, steps
//! per bar and hits) under a name. The arrangement lines saved loops up on bars, one lane, in any order, with no fixed length cap; clips may overlap (they
//! mix). Both are part of the project, so they are saved with it, undone with it and reach live followers and collab members with
//! it like every other change.

use crate::error::{CoreError, invalid};
use crate::model::{BAR_TICKS, Hit, KeyId, Loop, Project, length_from_wire, length_to_wire};
use crate::quantize::Grid;
use crate::time::{TICKS_PER_BEAT, Tick};
use serde::{Deserialize, Serialize};

/// A saved loop's id, unique in its project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SavedId(pub u32);

/// A loop in the bank: a copy of the loop strip (or a part of it) under a name. Its `length` is in ticks, any whole number of its
/// steps, down to one 1/64 step (60 ticks). On disk it is `beats` (rounded up) plus `ticks` only when it is not whole beats, so a
/// bank from before 2026-12-10 reads as whole beats, exactly, and a whole-beat loop is written as before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedWire", into = "SavedWire")]
pub struct SavedLoop {
    pub id: SavedId,
    pub name: String,
    pub length: Tick,
    pub subdivision: u8,
    pub hits: Vec<Hit>,
}

#[derive(Serialize, Deserialize)]
struct SavedWire {
    id: SavedId,
    name: String,
    beats: u16,
    subdivision: u8,
    hits: Vec<Hit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ticks: Option<Tick>,
}

impl From<SavedWire> for SavedLoop {
    fn from(w: SavedWire) -> Self {
        SavedLoop { id: w.id, name: w.name, length: length_from_wire(w.beats, w.ticks), subdivision: w.subdivision, hits: w.hits }
    }
}

impl From<SavedLoop> for SavedWire {
    fn from(s: SavedLoop) -> Self {
        let (beats, ticks) = length_to_wire(s.length);
        SavedWire { id: s.id, name: s.name, beats, subdivision: s.subdivision, hits: s.hits, ticks }
    }
}

impl SavedLoop {
    pub fn ticks(&self) -> Tick {
        self.length
    }

    /// The beats it reaches into (a part beat counted as one).
    pub fn beats(&self) -> u16 {
        u16::try_from(self.length.div_ceil(u64::from(TICKS_PER_BEAT))).unwrap_or(u16::MAX)
    }

    /// Its length in steps of its own grid.
    pub fn steps(&self) -> u32 {
        u32::try_from(self.length / u64::from(TICKS_PER_BEAT / u32::from(self.subdivision.max(1)))).unwrap_or(u32::MAX)
    }

    /// Its length as words: "2 bars", "1 bar", else as [`crate::model::length_text`] ("3 beats", "3 × 1/64").
    pub fn length_label(&self) -> String {
        if self.length.is_multiple_of(BAR_TICKS) {
            let n = self.length / BAR_TICKS;
            format!("{n} bar{}", if n == 1 { "" } else { "s" })
        } else {
            crate::model::length_text(self.length)
        }
    }

    /// Its length in bars, rounded up (the bars its clip's lane shows; the arrangement itself uses the exact [`SavedLoop::ticks`]).
    pub fn bars(&self) -> u16 {
        u16::try_from(self.length.div_ceil(BAR_TICKS)).unwrap_or(u16::MAX)
    }
}

/// A saved loop placed on the arrangement, starting `at` ticks from the start (a whole bar is [`BAR_TICKS`]; t159u lets a clip start
/// on a fraction of a bar). Files from before it hold `bar` instead: whole bars convert exactly. A clip on a whole bar is still
/// written as `{saved, bar}`; one off the bar is written as `{saved, bar: <the bar it starts in>, at}` so an older build still reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "ClipWire", into = "ClipWire")]
pub struct Clip {
    pub saved: SavedId,
    pub at: Tick,
}

impl Clip {
    /// A clip starting on bar `bar` (counting from 0).
    pub fn on_bar(saved: SavedId, bar: u16) -> Self {
        Clip { saved, at: u64::from(bar) * BAR_TICKS }
    }

    /// The bar it starts in (from 0), whole or not.
    pub fn bar(&self) -> u16 {
        u16::try_from(self.at / BAR_TICKS).unwrap_or(u16::MAX)
    }
}

#[derive(Serialize, Deserialize)]
struct ClipWire {
    saved: SavedId,
    #[serde(default)]
    bar: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Tick>,
}

impl From<ClipWire> for Clip {
    fn from(w: ClipWire) -> Self {
        Clip { saved: w.saved, at: w.at.unwrap_or(u64::from(w.bar) * BAR_TICKS) }
    }
}

impl From<Clip> for ClipWire {
    fn from(c: Clip) -> Self {
        ClipWire { saved: c.saved, bar: c.bar(), at: (!c.at.is_multiple_of(BAR_TICKS)).then_some(c.at) }
    }
}

/// Saved loops lined up on bars, and the division of a bar the window snaps them to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    pub clips: Vec<Clip>,
    /// Steps a bar is split into for placing clips (1 = whole bars, the default; 16 = sixteenths; 12 = eighth triplets). It must divide
    /// [`BAR_TICKS`]. Saved with the project.
    #[serde(default = "one_step", skip_serializing_if = "is_one")]
    pub steps_per_bar: u16,
}

fn one_step() -> u16 {
    1
}

fn is_one(n: &u16) -> bool {
    *n == 1
}

impl Default for Arrangement {
    fn default() -> Self {
        Arrangement { clips: Vec::new(), steps_per_bar: 1 }
    }
}

impl Arrangement {
    /// The steps a bar is split into for placing clips ("Bar" is 1).
    pub const DIVISIONS: [u16; 8] = [1, 4, 8, 12, 16, 24, 32, 64];

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    /// One step of the division, in ticks.
    pub fn step_ticks(&self) -> Tick {
        BAR_TICKS / u64::from(self.steps_per_bar.max(1))
    }

    /// `at` snapped to the nearest step of the division.
    pub fn snap(&self, at: Tick) -> Tick {
        let step = self.step_ticks();
        (at + step / 2) / step * step
    }
}

/// The longest a saved loop name is kept.
pub const MAX_NAME: usize = 40;
/// The most loops a bank holds.
pub const MAX_SAVED: usize = 64;

impl Project {
    pub fn saved(&self, id: SavedId) -> Option<&SavedLoop> {
        self.bank.iter().find(|s| s.id == id)
    }

    /// Saves the loop strip to the bank as `name` (or "Loop N" when empty) and returns its id.
    pub fn save_loop(&mut self, name: &str) -> Result<SavedId, CoreError> {
        if self.bank.len() >= MAX_SAVED {
            return Err(invalid(format!("the bank holds at most {MAX_SAVED} loops")));
        }
        let id = SavedId(self.bank.iter().map(|s| s.id.0 + 1).max().unwrap_or(1));
        let name = clean_name(name).unwrap_or_else(|| self.free_name());
        let l = &self.loop_;
        self.bank.push(SavedLoop { id, name, length: l.length, subdivision: l.subdivision, hits: l.hits.clone() });
        Ok(id)
    }

    fn free_name(&self) -> String {
        (1..).map(|n| format!("Loop {n}")).find(|n| !self.bank.iter().any(|s| &s.name == n)).expect("a free name")
    }

    pub fn rename_saved(&mut self, id: SavedId, name: &str) -> Result<(), CoreError> {
        let name = clean_name(name).ok_or_else(|| invalid("a loop name cannot be empty"))?;
        self.bank.iter_mut().find(|s| s.id == id).ok_or_else(|| no_saved(id))?.name = name;
        Ok(())
    }

    /// Removes a saved loop and its clips on the arrangement.
    pub fn delete_saved(&mut self, id: SavedId) -> Result<usize, CoreError> {
        let before = self.bank.len();
        self.bank.retain(|s| s.id != id);
        if self.bank.len() == before {
            return Err(no_saved(id));
        }
        let clips = self.arrangement.clips.len();
        self.arrangement.clips.retain(|c| c.saved != id);
        Ok(clips - self.arrangement.clips.len())
    }

    /// Moves the saved loop `id` so it sits at index `to` in the bank (0 is first). Clips keep their ids, so the arrangement is unchanged.
    pub fn move_saved(&mut self, id: SavedId, to: usize) -> Result<(), CoreError> {
        let from = self.bank.iter().position(|s| s.id == id).ok_or_else(|| no_saved(id))?;
        if self.bank.is_empty() {
            return Ok(());
        }
        let to = to.min(self.bank.len() - 1);
        if from == to {
            return Ok(());
        }
        let item = self.bank.remove(from);
        self.bank.insert(to, item);
        Ok(())
    }

    /// Puts a saved loop back on the loop strip: its length, its steps per bar (and the snap grid with them) and its hits.
    pub fn load_saved(&mut self, id: SavedId) -> Result<(), CoreError> {
        let s = self.saved(id).ok_or_else(|| no_saved(id))?.clone();
        Loop::check_length(s.length, s.subdivision)?;
        self.loop_.length = s.length;
        self.loop_.subdivision = s.subdivision;
        self.loop_.hits = s.hits;
        if let Some(g) = Grid::from_steps_per_beat(s.subdivision) {
            self.quantize.grid = g;
        }
        Ok(())
    }

    /// Places a saved loop on the arrangement: at `bar`, or after the last clip when None. Returns the clip's index.
    pub fn arrange(&mut self, id: SavedId, bar: Option<u16>) -> Result<usize, CoreError> {
        self.arrange_at(id, bar.map(|b| u64::from(b) * BAR_TICKS))
    }

    /// As [`Project::arrange`], at a tick (a fraction of a bar), or right after the last clip's exact end when None (a clip of a
    /// beat, or one 1/64 step, ends where the next one starts; after whole bars that is a bar line, as before).
    pub fn arrange_at(&mut self, id: SavedId, at: Option<Tick>) -> Result<usize, CoreError> {
        if self.saved(id).is_none() {
            return Err(no_saved(id));
        }
        let at = at.unwrap_or_else(|| self.arrangement_ticks().min(u64::from(u16::MAX) * BAR_TICKS));
        self.arrangement.clips.push(Clip { saved: id, at });
        Ok(self.arrangement.clips.len() - 1)
    }

    /// Moves clip `index` to start on `bar`.
    pub fn move_clip(&mut self, index: usize, bar: u16) -> Result<(), CoreError> {
        self.move_clip_to(index, u64::from(bar) * BAR_TICKS)
    }

    /// Moves clip `index` to start `at` ticks in.
    pub fn move_clip_to(&mut self, index: usize, at: Tick) -> Result<(), CoreError> {
        self.arrangement.clips.get_mut(index).ok_or_else(|| no_clip(index))?.at = at;
        Ok(())
    }

    /// Sets the steps a bar is split into for placing clips (one of [`Arrangement::DIVISIONS`]). Clips stay where they are.
    pub fn set_arrangement_division(&mut self, steps_per_bar: u16) -> Result<(), CoreError> {
        if steps_per_bar == 0 || !BAR_TICKS.is_multiple_of(u64::from(steps_per_bar)) {
            return Err(invalid(format!("a bar cannot be split into {steps_per_bar} steps")));
        }
        self.arrangement.steps_per_bar = steps_per_bar;
        Ok(())
    }

    /// Where clip `c` ends, in ticks (its loop's length).
    pub fn clip_end(&self, c: &Clip) -> Option<Tick> {
        Some(c.at + self.saved(c.saved)?.ticks())
    }

    pub fn remove_clip(&mut self, index: usize) -> Result<Clip, CoreError> {
        if index >= self.arrangement.clips.len() {
            return Err(no_clip(index));
        }
        Ok(self.arrangement.clips.remove(index))
    }

    /// Where the arrangement ends, in ticks: the end of its last clip, exactly (0 when it is empty). This is how long it plays and
    /// loops, and how long its export is.
    pub fn arrangement_ticks(&self) -> Tick {
        self.arrangement.clips.iter().filter_map(|c| self.clip_end(c)).max().unwrap_or(0)
    }

    /// Where the arrangement ends, in bars rounded up (0 when it is empty): the bars the lane shows. There is no fixed length cap: a clip
    /// may start on any bar a `u16` can name.
    pub fn arrangement_bars(&self) -> u32 {
        u32::try_from(self.arrangement_ticks().div_ceil(BAR_TICKS)).unwrap_or(u32::MAX)
    }

    /// The arrangement as one pattern: every clip's hits moved to where it starts, and its exact length in ticks (0 when empty; since
    /// 2026-12-10 not rounded up to a whole bar).
    pub fn arrangement_hits(&self) -> (Vec<Hit>, Tick) {
        let mut hits = Vec::new();
        for c in &self.arrangement.clips {
            let Some(s) = self.saved(c.saved) else { continue };
            hits.extend(s.hits.iter().map(|h| shifted(h, c.at)));
        }
        hits.sort_by_key(|h| (h.at, h.key));
        hits.dedup_by(|a, b| a.at == b.at && a.key == b.key);
        (hits, self.arrangement_ticks())
    }

    /// Drops a removed pad's hits from every saved loop (with the loop and the passes, in `remove_pad`).
    pub(crate) fn bank_forget_key(&mut self, key: KeyId) -> usize {
        let mut n = 0;
        for s in &mut self.bank {
            let before = s.hits.len();
            s.hits.retain(|h| h.key != key);
            n += before - s.hits.len();
        }
        n
    }

    pub(crate) fn check_bank(&self) -> Result<(), CoreError> {
        let mut seen = std::collections::BTreeSet::new();
        for s in &self.bank {
            if !seen.insert(s.id) {
                return Err(invalid(format!("two saved loops have the id {}", s.id.0)));
            }
            Loop::check_length(s.length, s.subdivision)?;
            for h in &s.hits {
                if self.key(h.key).is_none() {
                    return Err(invalid(format!("saved loop {} has a hit on key {} which does not exist", s.id.0, h.key.0)));
                }
                if h.at >= s.ticks() {
                    return Err(invalid(format!("saved loop {} has a hit at tick {} past its end", s.id.0, h.at)));
                }
            }
        }
        for c in &self.arrangement.clips {
            if self.saved(c.saved).is_none() {
                return Err(invalid(format!("the arrangement places saved loop {} which does not exist", c.saved.0)));
            }
        }
        Ok(())
    }
}

/// `h` moved later by `by` ticks (its press time with it).
pub fn shifted(h: &Hit, by: Tick) -> Hit {
    let mut c = *h;
    c.at += by;
    c.raw_at = h.raw_at.map(|r| r + by);
    c
}

pub(crate) fn clean_name(name: &str) -> Option<String> {
    let t: String = name.trim().chars().take(MAX_NAME).collect();
    (!t.is_empty()).then_some(t)
}

fn no_saved(id: SavedId) -> CoreError {
    invalid(format!("there is no saved loop {}", id.0))
}

fn no_clip(index: usize) -> CoreError {
    invalid(format!("there is no clip {} on the arrangement", index + 1))
}
