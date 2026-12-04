//! The loop bank and the arrangement (R2b). The bank holds the session's saved loops: copies of the loop strip (its length, steps
//! per bar and hits) under a name. The arrangement lines saved loops up on bars, one lane, in any order, with no fixed length cap; clips may overlap (they
//! mix). Both are part of the project, so they are saved with it, undone with it and reach live followers and collab members with
//! it like every other change.

use crate::error::{CoreError, invalid};
use crate::model::{BAR_TICKS, BEATS_PER_BAR, Hit, KeyId, Loop, Project};
use crate::quantize::Grid;
use crate::time::{TICKS_PER_BEAT, Tick};
use serde::{Deserialize, Serialize};

/// A saved loop's id, unique in its project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SavedId(pub u32);

/// A loop in the bank: a copy of the loop strip under a name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLoop {
    pub id: SavedId,
    pub name: String,
    pub beats: u16,
    pub subdivision: u8,
    pub hits: Vec<Hit>,
}

impl SavedLoop {
    pub fn ticks(&self) -> Tick {
        u64::from(self.beats) * u64::from(TICKS_PER_BEAT)
    }

    /// Its length in bars, rounded up (what it takes on the arrangement).
    pub fn bars(&self) -> u16 {
        self.beats.div_ceil(BEATS_PER_BAR)
    }
}

/// A saved loop placed on the arrangement, starting on bar `bar` (counting from 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub saved: SavedId,
    pub bar: u16,
}

/// Saved loops lined up on bars.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrangement {
    pub clips: Vec<Clip>,
}

impl Arrangement {
    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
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
        self.bank.push(SavedLoop { id, name, beats: l.beats, subdivision: l.subdivision, hits: l.hits.clone() });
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
        Loop::check_shape(s.beats, s.subdivision)?;
        self.loop_.beats = s.beats;
        self.loop_.subdivision = s.subdivision;
        self.loop_.hits = s.hits;
        if let Some(g) = Grid::from_steps_per_beat(s.subdivision) {
            self.quantize.grid = g;
        }
        Ok(())
    }

    /// Places a saved loop on the arrangement: at `bar`, or after the last clip when None. Returns the clip's index.
    pub fn arrange(&mut self, id: SavedId, bar: Option<u16>) -> Result<usize, CoreError> {
        if self.saved(id).is_none() {
            return Err(no_saved(id));
        }
        let bar = bar.unwrap_or_else(|| u16::try_from(self.arrangement_bars()).unwrap_or(u16::MAX));
        self.arrangement.clips.push(Clip { saved: id, bar });
        Ok(self.arrangement.clips.len() - 1)
    }

    /// Moves clip `index` to start on `bar`.
    pub fn move_clip(&mut self, index: usize, bar: u16) -> Result<(), CoreError> {
        self.arrangement.clips.get_mut(index).ok_or_else(|| no_clip(index))?.bar = bar;
        Ok(())
    }

    pub fn remove_clip(&mut self, index: usize) -> Result<Clip, CoreError> {
        if index >= self.arrangement.clips.len() {
            return Err(no_clip(index));
        }
        Ok(self.arrangement.clips.remove(index))
    }

    /// Where the arrangement ends, in bars (0 when it is empty). There is no fixed length cap: a clip
    /// may start on any bar a `u16` can name.
    pub fn arrangement_bars(&self) -> u32 {
        self.arrangement.clips.iter().filter_map(|c| Some(u32::from(c.bar) + u32::from(self.saved(c.saved)?.bars()))).max().unwrap_or(0)
    }

    /// The arrangement as one pattern: every clip's hits moved to its bar, over its whole length in beats (0 when empty).
    pub fn arrangement_hits(&self) -> (Vec<Hit>, u32) {
        let mut hits = Vec::new();
        for c in &self.arrangement.clips {
            let Some(s) = self.saved(c.saved) else { continue };
            let at = u64::from(c.bar) * BAR_TICKS;
            hits.extend(s.hits.iter().map(|h| shifted(h, at)));
        }
        hits.sort_by_key(|h| (h.at, h.key));
        hits.dedup_by(|a, b| a.at == b.at && a.key == b.key);
        (hits, self.arrangement_bars().saturating_mul(u32::from(BEATS_PER_BAR)))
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
            Loop::check_shape(s.beats, s.subdivision)?;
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

fn clean_name(name: &str) -> Option<String> {
    let t: String = name.trim().chars().take(MAX_NAME).collect();
    (!t.is_empty()).then_some(t)
}

fn no_saved(id: SavedId) -> CoreError {
    invalid(format!("there is no saved loop {}", id.0))
}

fn no_clip(index: usize) -> CoreError {
    invalid(format!("there is no clip {} on the arrangement", index + 1))
}
