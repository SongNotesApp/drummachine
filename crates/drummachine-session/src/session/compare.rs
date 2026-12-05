//! Compare (t161u): another bank loop shown against the loop strip for notation only. It is drawn as a faint ghost over the
//! strip's cells, or as a read-only strip of its own, and lined up in time, so a longer or shorter loop, or one on another steps-
//! per-bar division, still reads against the strip. It never edits or places anything and it is not heard. The choice is the
//! window's own (not saved with the project, not undoable); a loop deleted from the bank ends it.

use super::Session;
use drummachine_core::bank::{SavedId, SavedLoop};
use drummachine_core::model::tile;
use drummachine_core::time::{TICKS_PER_BEAT, Tick};
use drummachine_core::{CoreError, Hit};

impl Session {
    /// The bank loop being compared, when there is one (and it is still in the bank).
    pub fn compare_target(&self) -> Option<&SavedLoop> {
        let id = self.compare?;
        self.project.bank.iter().find(|s| s.id == id)
    }

    /// Picks the bank loop to compare against, or `None` to stop comparing.
    pub fn set_compare(&mut self, id: Option<SavedId>) -> Result<(), CoreError> {
        if let Some(id) = id
            && !self.project.bank.iter().any(|s| s.id == id)
        {
            return Err(CoreError::Invalid("no such saved loop to compare".into()));
        }
        self.compare = id;
        Ok(())
    }

    /// Whether the compare loop is drawn as a strip of its own instead of a ghost over the cells.
    pub fn compare_separate(&self) -> bool {
        self.compare_separate
    }

    pub fn set_compare_separate(&mut self, separate: bool) {
        self.compare_separate = separate;
    }

    /// The compare loop's hits laid over the strip's own span (repeated while the strip is longer, cut where it is shorter).
    fn compare_hits(&self) -> Vec<Hit> {
        let Some(c) = self.compare_target() else { return Vec::new() };
        tile(&c.hits, c.ticks(), u64::from(self.strip_beats()) * u64::from(TICKS_PER_BEAT))
    }

    /// Whether the compare loop has a hit for pad `pad` in cell `step` of a grid of `subdivision` steps a beat laid over the strip.
    pub fn compare_lit(&self, pad: usize, step: u32, subdivision: u8) -> bool {
        let Some(key) = self.key_at(pad) else { return false };
        let per: Tick = u64::from(TICKS_PER_BEAT / u32::from(subdivision.max(1)));
        self.compare_hits().iter().any(|h| h.key == key && h.at / per.max(1) == u64::from(step))
    }

    /// The cells of the compare strip (its own subdivision over the strip's span) and its steps a beat.
    pub fn compare_cells(&self) -> Option<(u32, u8)> {
        let c = self.compare_target()?;
        Some((self.strip_beats() * u32::from(c.subdivision.max(1)), c.subdivision.max(1)))
    }

    /// The pads the compare loop has hits on, in pad order (the read-only strip draws only these).
    pub fn compare_pads(&self) -> Vec<usize> {
        let Some(c) = self.compare_target() else { return Vec::new() };
        (0..self.pad_count()).filter(|&i| self.key_at(i).is_some_and(|k| c.hits.iter().any(|h| h.key == k))).collect()
    }
}
