//! Bars of the loop strip: cloning a bar onto the end, and sections (a run of whole bars) moved, saved to the bank or deleted; any run
//! of whole beats saves to the bank as a shorter loop.
//!
//! Only the step loop changes. Its hits are stored in ticks, so a bar's hits travel with it by whole bars (their recorded `raw_at` and
//! gate lengths with them) and stay on the same steps of the grid. Recorded passes, the timeline, pads, sounds and the tempo are not
//! touched: passes are what was played and keep their own length. Every edit here needs a loop of whole bars.

use crate::bank::{MAX_SAVED, SavedId, SavedLoop, clean_name};
use crate::error::{CoreError, invalid};
use crate::model::{BAR_TICKS, BEATS_PER_BAR, Hit, Loop, Project};
use crate::time::{TICKS_PER_BEAT, Tick};

/// Bars as a range for messages and names: "bar 3" or "bars 2-4" (an en dash).
pub fn bars_text(start: u16, count: u16) -> String {
    if count <= 1 { format!("bar {}", start + 1) } else { format!("bars {}\u{2013}{}", start + 1, start + count) }
}

/// Beats as a place in the loop, bar by bar: "Bar 2 beat 3", "Bar 2 beats 1–2", or across bars "Bars 2.3–3.2" (bar.beat, from 1).
pub fn beats_text(start: u16, count: u16) -> String {
    let at = |b: u16| (b / BEATS_PER_BAR + 1, b % BEATS_PER_BAR + 1);
    let ((b0, k0), (b1, k1)) = (at(start), at(start + count.max(1) - 1));
    if count <= 1 {
        format!("Bar {b0} beat {k0}")
    } else if b0 == b1 {
        format!("Bar {b0} beats {k0}\u{2013}{k1}")
    } else {
        format!("Bars {b0}.{k0}\u{2013}{b1}.{k1}")
    }
}

/// `h` moved by `by` ticks, its recorded time with it (never before the start).
fn moved(h: &Hit, by: i64) -> Hit {
    let shift = |t: Tick| u64::try_from(i64::try_from(t).unwrap_or(i64::MAX).saturating_add(by)).unwrap_or(0);
    let mut c = *h;
    c.at = shift(h.at);
    c.raw_at = h.raw_at.map(shift);
    c
}

fn bar_of(h: &Hit) -> u16 {
    u16::try_from(h.at / BAR_TICKS).unwrap_or(u16::MAX)
}

impl Project {
    /// The loop's length in whole bars; refused when it is not whole bars.
    fn whole_bars(&self) -> Result<u16, CoreError> {
        let beats = self.loop_.beats;
        if !beats.is_multiple_of(BEATS_PER_BAR) {
            return Err(invalid(format!("the loop is {beats} beats, not whole bars: set Bars first")));
        }
        Ok(beats / BEATS_PER_BAR)
    }

    /// Checks that `count` bars from bar `start` (from 0) are in the loop, and returns the loop's bars.
    fn section_bars(&self, start: u16, count: u16) -> Result<u16, CoreError> {
        let bars = self.whole_bars()?;
        if count == 0 {
            return Err(invalid("a section has at least one bar"));
        }
        if u32::from(start) + u32::from(count) > u32::from(bars) {
            return Err(invalid(format!("the loop has {bars} bars, no {}", bars_text(start, count))));
        }
        Ok(bars)
    }

    /// Clones bar `bar` (counting from 0) onto the end of the loop as a new last bar; the other bars stay where they are. Returns the
    /// new bar. Refused at [`Loop::MAX_BARS`] and on a loop that is not whole bars.
    pub fn clone_bar(&mut self, bar: u16) -> Result<u16, CoreError> {
        let bars = self.section_bars(bar, 1)?;
        if bars >= Loop::MAX_BARS {
            return Err(invalid(format!("a loop has at most {} bars", Loop::MAX_BARS)));
        }
        Loop::check_shape(self.loop_.beats + BEATS_PER_BAR, self.loop_.subdivision)?;
        let by = i64::from(bars - bar) * BAR_TICKS as i64;
        let copies: Vec<Hit> = self.loop_.hits.iter().filter(|h| bar_of(h) == bar).map(|h| moved(h, by)).collect();
        self.loop_.hits.extend(copies);
        self.loop_.hits.sort_by_key(|h| (h.at, h.key));
        self.loop_.beats += BEATS_PER_BAR;
        Ok(bars)
    }

    /// Moves the `count` bars from bar `start` so the section starts at bar `to` (both from 0; `to` counts in the loop as it is
    /// after the move, so `0..=bars - count`). The bars in between close up the gap. The loop keeps its length.
    pub fn move_bars(&mut self, start: u16, count: u16, to: u16) -> Result<(), CoreError> {
        let bars = self.section_bars(start, count)?;
        if u32::from(to) + u32::from(count) > u32::from(bars) {
            return Err(invalid(format!("{} cannot start at bar {} of {bars}", bars_text(start, count), to + 1)));
        }
        // the new order of the old bars, and where each old bar lands
        let mut order: Vec<u16> = (0..bars).filter(|b| *b < start || *b >= start + count).collect();
        let at = usize::from(to);
        order.splice(at..at, start..start + count);
        let mut lands = vec![0u16; usize::from(bars)];
        for (new, old) in order.iter().enumerate() {
            lands[usize::from(*old)] = new as u16;
        }
        for h in &mut self.loop_.hits {
            let old = bar_of(h);
            if let Some(new) = lands.get(usize::from(old)) {
                *h = moved(h, (i64::from(*new) - i64::from(old)) * BAR_TICKS as i64);
            }
        }
        self.loop_.hits.sort_by_key(|h| (h.at, h.key));
        Ok(())
    }

    /// Deletes the `count` bars from bar `start` (from 0): their steps go, the bars after them move up and the loop is that much
    /// shorter. A loop keeps at least one bar.
    pub fn delete_bars(&mut self, start: u16, count: u16) -> Result<(), CoreError> {
        let bars = self.section_bars(start, count)?;
        if count >= bars {
            return Err(invalid("a loop keeps at least one bar"));
        }
        let by = -(i64::from(count) * BAR_TICKS as i64);
        let end = start + count;
        self.loop_.hits =
            self.loop_.hits.iter().filter(|h| !(start..end).contains(&bar_of(h))).map(|h| if bar_of(h) >= end { moved(h, by) } else { *h }).collect();
        self.loop_.hits.sort_by_key(|h| (h.at, h.key));
        self.loop_.beats -= count * BEATS_PER_BAR;
        Ok(())
    }

    /// Saves the `count` bars from bar `start` (from 0) to the bank as a loop of its own, `count` bars long with the loop's steps per
    /// bar, named `name` (or "Bars 2–3" when empty, made unique). The loop strip is unchanged. Returns the saved loop's id.
    pub fn save_bars(&mut self, start: u16, count: u16, name: &str) -> Result<SavedId, CoreError> {
        self.section_bars(start, count)?;
        let mut base = bars_text(start, count);
        base.replace_range(..1, &base[..1].to_uppercase());
        self.save_span(start * BEATS_PER_BAR, count * BEATS_PER_BAR, name, base)
    }

    /// Saves the `count` beats from beat `start` (from 0, counted through the loop) to the bank as a shorter loop of its own: `count`
    /// beats long (one beat at least, so a single beat or half a bar works) with the loop's steps per beat, named `name` (or after
    /// its beats, "Bar 2 beats 1–2", when empty, made unique). Any loop length works, whole bars or not. The strip is unchanged.
    pub fn save_beats(&mut self, start: u16, count: u16, name: &str) -> Result<SavedId, CoreError> {
        let beats = self.loop_.beats;
        if count == 0 {
            return Err(invalid("a section has at least one beat"));
        }
        if u32::from(start) + u32::from(count) > u32::from(beats) {
            return Err(invalid(format!("the loop has {beats} beats, no {}", beats_text(start, count))));
        }
        let base = if start.is_multiple_of(BEATS_PER_BAR) && count.is_multiple_of(BEATS_PER_BAR) {
            let mut t = bars_text(start / BEATS_PER_BAR, count / BEATS_PER_BAR);
            t.replace_range(..1, &t[..1].to_uppercase());
            t
        } else {
            beats_text(start, count)
        };
        self.save_span(start, count, name, base)
    }

    /// Saves `count` beats from beat `start` (checked) to the bank under `name`, or `base` made unique.
    fn save_span(&mut self, start: u16, count: u16, name: &str, base: String) -> Result<SavedId, CoreError> {
        if self.bank.len() >= MAX_SAVED {
            return Err(invalid(format!("the bank holds at most {MAX_SAVED} loops")));
        }
        Loop::check_shape(count, self.loop_.subdivision)?;
        let id = SavedId(self.bank.iter().map(|s| s.id.0 + 1).max().unwrap_or(1));
        let name = clean_name(name).unwrap_or_else(|| {
            (1..)
                .map(|n| if n == 1 { base.clone() } else { format!("{base} ({n})") })
                .find(|n| !self.bank.iter().any(|s| &s.name == n))
                .expect("a free name")
        });
        let beat = u64::from(TICKS_PER_BEAT);
        let (from, to) = (u64::from(start) * beat, u64::from(start + count) * beat);
        let by = -i64::try_from(from).unwrap_or(i64::MAX);
        let hits = self.loop_.hits.iter().filter(|h| h.at >= from && h.at < to).map(|h| moved(h, by)).collect();
        self.bank.push(SavedLoop { id, name, beats: count, subdivision: self.loop_.subdivision, hits });
        Ok(id)
    }
}
