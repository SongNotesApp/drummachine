//! Bars of the loop strip: the clone button puts a copy of its bar on the end, and a section of bars (picked on the bar numbers over
//! the strip) moves a bar at a time, saves to the bank as a loop of its own, or is deleted. Each change is one Undo.
//!
//! The section belongs to this window, like the pass selection: it is not saved, not undone and not sent to collaborators. It shows
//! only while the strip shows the step loop in whole bars (not with a pass selected), and it follows the bars when they move.

use super::Session;
use drummachine_core::CoreError;
use drummachine_core::bank::SavedId;
use drummachine_core::bars::bars_text;

impl Session {
    /// The loop's bars when the strip shows the step loop in whole bars (what bar edits need), else None.
    fn editable_bars(&self) -> Option<u16> {
        let beats = self.project.loop_.beats;
        (self.selected_pass().is_none() && beats.is_multiple_of(drummachine_core::BEATS_PER_BAR)).then_some(beats / drummachine_core::BEATS_PER_BAR)
    }

    /// The picked section as its first bar (from 0) and how many bars, when there is one that fits the loop.
    pub fn bar_section(&self) -> Option<(u16, u16)> {
        let bars = self.editable_bars()?;
        let (a, b) = self.bar_pick?;
        let (start, end) = (a.min(b), a.max(b));
        (end < bars).then_some((start, end - start + 1))
    }

    /// Whether bar `bar` (from 0) is in the picked section.
    pub fn bar_in_section(&self, bar: u16) -> bool {
        self.bar_section().is_some_and(|(start, count)| bar >= start && bar < start + count)
    }

    /// A click on bar `bar`'s number (from 0). Alone it picks that bar (or lets go of it when it is the whole section); with
    /// `extend` (Shift on the desktop, a long press on the phone) the section stretches from the bar picked first to this one.
    pub fn pick_bar(&mut self, bar: u16, extend: bool) -> bool {
        let Some(bars) = self.editable_bars() else {
            self.message = Some("Sections are bars of the step loop: pick them with no pass selected and a loop of whole bars".into());
            return false;
        };
        if bar >= bars {
            self.message = Some(format!("The loop has {bars} bars, no bar {}", bar + 1));
            return false;
        }
        let current = self.bar_section();
        self.beat_pick = None;
        self.bar_pick = match (extend, current, self.bar_pick) {
            (true, Some(_), Some((anchor, _))) => Some((anchor, bar)),
            (false, Some((start, 1)), _) if start == bar => None,
            _ => Some((bar, bar)),
        };
        self.message = Some(match self.bar_section() {
            Some((start, count)) => {
                let mut t = bars_text(start, count);
                t.replace_range(..1, &t[..1].to_uppercase());
                let them = if count == 1 { "it" } else { "them" };
                format!("{t} picked: move {them}, save {them} to the bank or delete {them}")
            }
            None => "No bars picked".into(),
        });
        true
    }

    /// Lets go of the picked section (bars or beats).
    pub fn clear_bar_section(&mut self) {
        self.bar_pick = None;
        self.beat_pick = None;
    }

    /// The picked run of beats as its first beat (from 0, through the loop) and how many beats, when one fits the step loop.
    pub fn beat_section(&self) -> Option<(u16, u16)> {
        if self.selected_pass().is_some() {
            return None;
        }
        let (a, b) = self.beat_pick?;
        let (start, end) = (a.min(b), a.max(b));
        (end < self.project.loop_.beats).then_some((start, end - start + 1))
    }

    /// Whether beat `beat` (from 0, through the loop) is in the picked run of beats.
    pub fn beat_in_section(&self, beat: u16) -> bool {
        self.beat_section().is_some_and(|(start, count)| beat >= start && beat < start + count)
    }

    /// Picks the beats from `from` to `to` (from 0, either order, through the loop): a drag over the bar header, or a long-press drag
    /// on the phone. Picking the one picked beat again lets go of it. Takes the place of a picked run of bars.
    pub fn pick_beats(&mut self, from: u16, to: u16) -> bool {
        if self.selected_pass().is_some() {
            self.message = Some("Pick beats of the step loop: with a pass selected the strip shows the pass".into());
            return false;
        }
        let beats = self.project.loop_.beats;
        if from.max(to) >= beats {
            self.message = Some(format!("The loop has {beats} beats"));
            return false;
        }
        self.bar_pick = None;
        self.beat_pick = if from == to && self.beat_section() == Some((from, 1)) { None } else { Some((from, to)) };
        self.message = Some(match self.beat_section() {
            Some((start, count)) => format!(
                "{} picked ({count} beat{}): save to the bank as a shorter loop",
                drummachine_core::bars::beats_text(start, count),
                if count == 1 { "" } else { "s" }
            ),
            None => "No beats picked".into(),
        });
        true
    }

    /// Saves the picked run of beats to the bank as a shorter loop of its own, named `name` (or after its place when empty). Undoable.
    pub fn save_beat_section(&mut self, name: &str) -> Result<SavedId, CoreError> {
        let (start, count) =
            self.beat_section().ok_or_else(|| CoreError::Invalid("pick beats first: drag over the bar header above the loop strip".into()))?;
        let id = self.edit("saving the beats", |s| s.project.save_beats(start, count, name))?;
        let name = self.saved_name(id);
        let place = drummachine_core::bars::beats_text(start, count);
        let place = format!("{}{}", place[..1].to_lowercase(), &place[1..]);
        self.message = Some(format!("Saved {place} to the bank as \"{name}\""));
        Ok(id)
    }

    /// Clones bar `bar` (from 0) onto the end of the loop, so the loop grows by one bar (up to 16). Undoable.
    pub fn clone_bar(&mut self, bar: u16) -> Result<(), CoreError> {
        let new = self.edit("cloning the bar", |s| {
            s.discard_recording();
            s.project.clone_bar(bar)
        })?;
        self.message = Some(format!("Cloned bar {} to the end as bar {} (the loop is {} bars)", bar + 1, new + 1, new + 1));
        Ok(())
    }

    fn section_or_err(&self) -> Result<(u16, u16), CoreError> {
        self.bar_section().ok_or_else(|| CoreError::Invalid("pick bars first: click a bar number over the loop strip".into()))
    }

    /// Moves the picked section `by` bars (negative is earlier), stopping at either end of the loop; the section stays picked on its
    /// new bars. Undoable.
    pub fn move_bar_section(&mut self, by: i32) -> Result<(), CoreError> {
        let (start, count) = self.section_or_err()?;
        let bars = self.editable_bars().unwrap_or(0);
        let to = (i32::from(start) + by).clamp(0, i32::from(bars - count)) as u16;
        if to == start {
            self.message = Some(format!("{} cannot move {}", bars_text(start, count), if by < 0 { "earlier" } else { "later" }));
            return Ok(());
        }
        self.edit("moving the bars", |s| {
            s.discard_recording();
            s.project.move_bars(start, count, to)
        })?;
        self.bar_pick = Some((to, to + count - 1));
        self.message = Some(format!("Moved {} to {}", bars_text(start, count), bars_text(to, count)));
        Ok(())
    }

    /// Deletes the picked section: the bars after it move up and the loop is shorter (a loop keeps one bar). Undoable.
    pub fn delete_bar_section(&mut self) -> Result<(), CoreError> {
        let (start, count) = self.section_or_err()?;
        self.edit("deleting the bars", |s| {
            s.discard_recording();
            s.project.delete_bars(start, count)
        })?;
        self.bar_pick = None;
        let bars = self.bars();
        self.message = Some(format!("Deleted {} (the loop is {bars} bar{})", bars_text(start, count), if bars == 1 { "" } else { "s" }));
        Ok(())
    }

    /// Saves the picked section to the bank as a loop of its own, named `name` (or after its bars when empty). Undoable.
    pub fn save_bar_section(&mut self, name: &str) -> Result<SavedId, CoreError> {
        let (start, count) = self.section_or_err()?;
        let id = self.edit("saving the bars", |s| s.project.save_bars(start, count, name))?;
        let name = self.saved_name(id);
        self.message = Some(format!("Saved {} to the bank as \"{name}\"", bars_text(start, count)));
        Ok(id)
    }
}
