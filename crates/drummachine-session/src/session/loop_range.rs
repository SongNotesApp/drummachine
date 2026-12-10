//! The loop (cycle) range on the arrangement and song rulers, rewinding, and clearing the loop strip.
//!
//! A range is saved with the project, one for the arrangement and one for the song. While it is on, playback in that view goes from
//! its end back to its start without a seam (see [`drummachine_core::render::looping_scene_region`]): starting ahead of it plays into
//! it and then goes round; starting after it plays to the song's end, wraps to the start and then goes round. Turning it off keeps the
//! range. Setting, moving, typing and toggling it are each one Undo.

use super::{Session, View};
use drummachine_core::CoreError;
use drummachine_core::model::BAR_TICKS;
use drummachine_core::model::LoopRange;
use drummachine_core::render::{LoopSource, SceneRegion};
use drummachine_core::time::{TICKS_PER_BEAT, Tick};

/// Beats in a bar.
const BAR: u32 = drummachine_core::BEATS_PER_BAR as u32;

/// The undo name of a change to a loop range.
const RANGE: &str = "the loop range";

/// How long a range a toggle makes when none was set, in bars.
const DEFAULT_BARS: u32 = 4;

impl Session {
    /// The view whose ruler the loop range belongs to: the arrangement or the song, else none.
    fn range_view(&self) -> Option<View> {
        matches!(self.view, View::Arrangement | View::Song).then_some(self.view)
    }

    /// The loop range of the view showing (the arrangement's or the song's), set or not; `None` in the other views.
    pub fn loop_range(&self) -> Option<LoopRange> {
        self.range_view().map(|v| self.range_of(v))
    }

    fn range_of(&self, view: View) -> LoopRange {
        match view {
            View::Arrangement => self.project.arrangement_loop,
            _ => self.project.timeline_loop,
        }
    }

    fn range_mut(&mut self, view: View) -> &mut LoopRange {
        match view {
            View::Arrangement => &mut self.project.arrangement_loop,
            _ => &mut self.project.timeline_loop,
        }
    }

    /// Sets the loop range of the view showing to beats `[start, end)` and turns it on (one Undo). See [`Session::set_loop_range_ticks`].
    pub fn set_loop_range(&mut self, start: u32, end: u32) -> Result<(), CoreError> {
        let tpb = u64::from(TICKS_PER_BEAT);
        self.set_loop_range_ticks(u64::from(start) * tpb, u64::from(end) * tpb)
    }

    /// The step the loop range snaps to in the view showing: the arrangement's division when it splits a bar finer than whole bars,
    /// else a beat.
    pub fn loop_range_step(&self) -> Tick {
        self.range_step_in(self.view)
    }

    fn range_step_in(&self, view: View) -> Tick {
        let tpb = u64::from(TICKS_PER_BEAT);
        if view == View::Arrangement && self.arrangement_division() > 1 { self.arrangement_step_ticks() } else { tpb }
    }

    /// The step a drag on a loop bar snaps to. On the arrangement's bar with a division finer than whole bars (a beat, 1/16, a
    /// triplet, down to 1/64) that is one step of the division, whether or not `fine` (Alt) is held, so a range can start and
    /// end anywhere a clip can (no division is coarser than a beat); otherwise a bar, or a beat when `fine`. Whatever it returns,
    /// [`Session::set_loop_range_ticks`] keeps as it is.
    pub fn loop_range_drag_step(&self, arrangement_lane: bool, fine: bool) -> Tick {
        let tpb = u64::from(TICKS_PER_BEAT);
        let division = self.arrangement_division();
        if arrangement_lane && division > 1 {
            self.arrangement_step_ticks()
        } else if fine {
            tpb
        } else {
            BAR_TICKS
        }
    }

    /// Sets the loop range of the view showing to ticks `[start, end)`, snapped to [`Session::loop_range_step`], and turns it on (one
    /// Undo). The two may come in either order; a range is at least a step long.
    pub fn set_loop_range_ticks(&mut self, start: Tick, end: Tick) -> Result<(), CoreError> {
        let Some(view) = self.range_view() else { return Ok(()) };
        self.set_range_in(view, start, end)
    }

    /// `[start, end)` as [`Session::set_loop_range_ticks`] would keep it in `view`: snapped to the step, either order, at least a step long.
    fn snapped_range_in(&self, view: View, start: Tick, end: Tick) -> (Tick, Tick) {
        let step = self.range_step_in(view).max(1);
        let snap = |t: Tick| (t + step / 2) / step * step;
        let (start, end) = (snap(start), snap(end));
        (start.min(end), start.max(end).max(start.min(end) + step))
    }

    fn set_range_in(&mut self, view: View, start: Tick, end: Tick) -> Result<(), CoreError> {
        let (a, b) = self.snapped_range_in(view, start, end);
        let want = LoopRange { start: a, end: b, on: true };
        if self.range_of(view) == want {
            return Ok(());
        }
        self.edit(RANGE, |s| {
            *s.range_mut(view) = want;
            Ok(())
        })?;
        self.message = Some(loop_range_text(a, b));
        Ok(())
    }

    /// The arrangement's loop range (set or not, on or off), whatever view is showing. The phone's arrangement lane shows it all the time;
    /// it only plays while the arrangement does.
    pub fn arrangement_loop_range(&self) -> LoopRange {
        self.range_of(View::Arrangement)
    }

    /// What the arrangement's range would be for ticks `[start, end)` dragged out: snapped to the arrangement's division (any
    /// order, at least a step long), with its words as the Loop message reads ("Loop bar 2 to bar 2 + 1/12"). Changes nothing.
    pub fn arrangement_loop_preview(&self, start: Tick, end: Tick) -> (Tick, Tick, String) {
        let (a, b) = self.snapped_range_in(View::Arrangement, start, end);
        (a, b, loop_range_text(a, b))
    }

    /// Sets the arrangement's loop range to ticks `[start, end)` snapped to its division, and turns it on (one Undo), whatever view
    /// is showing.
    pub fn set_arrangement_loop_ticks(&mut self, start: Tick, end: Tick) -> Result<(), CoreError> {
        self.set_range_in(View::Arrangement, start, end)
    }

    /// Turns the arrangement's loop range on or off (one Undo), keeping it; with none set, makes one four bars long from the playhead's bar.
    pub fn toggle_arrangement_loop(&mut self) -> Result<(), CoreError> {
        self.toggle_range_in(View::Arrangement)
    }

    /// Takes the arrangement's loop range away (one Undo): no range, and looping is off.
    pub fn clear_arrangement_loop(&mut self) -> Result<(), CoreError> {
        self.clear_range_in(View::Arrangement)
    }

    /// Takes the loop range of the view showing away (one Undo). `Ok` and a message when there is none.
    pub fn clear_loop_range(&mut self) -> Result<(), CoreError> {
        let Some(view) = self.range_view() else { return Ok(()) };
        self.clear_range_in(view)
    }

    fn clear_range_in(&mut self, view: View) -> Result<(), CoreError> {
        if self.range_of(view).is_unset() {
            self.message = Some("There is no loop range to clear".into());
            return Ok(());
        }
        self.edit(RANGE, |s| {
            *s.range_mut(view) = LoopRange::default();
            Ok(())
        })?;
        self.message = Some("Cleared the loop range".into());
        Ok(())
    }

    /// Sets where the range starts, as typed: `bar` or `bar.beat`, counted from 1. Keeps its end (or moves it a bar on, when the start
    /// would pass it).
    pub fn type_loop_start(&mut self, text: &str) -> Result<(), CoreError> {
        let Some(r) = self.loop_range() else { return Ok(()) };
        let start = parse_position(text)?;
        let end = if r.end > start { r.end } else { start + BAR_TICKS };
        self.set_loop_range_ticks(start, end)
    }

    /// Sets where the range ends, as typed (`bar` or `bar.beat`: the bar line or beat it stops at). Keeps its start.
    pub fn type_loop_end(&mut self, text: &str) -> Result<(), CoreError> {
        let Some(r) = self.loop_range() else { return Ok(()) };
        let end = parse_position(text)?;
        if end <= r.start {
            return Err(CoreError::Invalid(format!("the loop has to end after it starts ({})", position_label(r.start))));
        }
        self.set_loop_range_ticks(r.start, end)
    }

    /// Turns the view's loop range on or off (one Undo), keeping it. With none set, makes one four bars long from the bar the playhead is in.
    pub fn toggle_loop_range(&mut self) -> Result<(), CoreError> {
        let Some(view) = self.range_view() else {
            self.message = Some("The loop range is on the arrangement and song rulers".into());
            return Ok(());
        };
        self.toggle_range_in(view)
    }

    fn toggle_range_in(&mut self, view: View) -> Result<(), CoreError> {
        let mut r = self.range_of(view);
        if r.end <= r.start {
            let bar = self.playhead_beats().map_or(0, |b| (b.max(0.0) as u32) / BAR);
            r = LoopRange::beats(bar * BAR, (bar + DEFAULT_BARS) * BAR, false);
        }
        r.on = !r.on;
        self.edit(RANGE, |s| {
            *s.range_mut(view) = r;
            Ok(())
        })?;
        self.message = Some(if r.on { format!("Looping {} to {}", position_label(r.start), position_label(r.end)) } else { "Loop off".into() });
        Ok(())
    }

    /// Where rewind goes, in ticks: the start of the loop range when it is set and on, else the song's start.
    pub fn rewind_target(&self) -> Tick {
        self.loop_range().and_then(|r| r.active_ticks().map(|(s, _)| s)).unwrap_or(0)
    }

    /// What rewind does, for its tooltip.
    pub fn rewind_label(&self) -> String {
        match self.rewind_target() {
            0 if self.loop_range().is_some_and(|r| r.on) => "Rewind to the loop start, bar 1 (Home)".into(),
            0 => "Rewind to the start, bar 1 (Home)".into(),
            b => format!("Rewind to the loop start, {} (Home)", position_label(b)),
        }
    }

    /// Goes to the loop range's start when it is on, else to the song's start. Playing, it jumps and plays on; stopped, it parks there.
    pub fn rewind(&mut self) {
        self.seek_beats(self.rewind_target() as f64 / f64::from(TICKS_PER_BEAT));
    }

    /// Empties the step loop (every pad's steps and recorded hits in it), one Undo. Pads, sounds, settings, the loop's length and the
    /// tempo stay; saved loops, the arrangement and the song's passes are not touched.
    pub fn clear_loop_strip(&mut self) -> Result<(), CoreError> {
        if self.project.loop_.hits.is_empty() {
            self.message = Some("The loop is already empty".into());
            return Ok(());
        }
        self.edit("clearing the loop", |s| {
            s.project.loop_.hits.clear();
            Ok(())
        })?;
        self.message = Some("Cleared the loop".into());
        Ok(())
    }

    /// The range the engine should go round for song tick `tick`, given what plays: in it, the range's own scene; ahead of it, a
    /// lead-in; after it (or no range, or not the arrangement or the song), none.
    pub(super) fn region_for(&self, source: &LoopSource, tick: Tick) -> Option<SceneRegion> {
        if self.external || !matches!(source, LoopSource::Timeline | LoopSource::Arrangement) {
            return None;
        }
        let (start, end) = self.range_view().map(|v| self.range_of(v))?.active_ticks()?;
        if tick >= end {
            return None;
        }
        Some(SceneRegion { start, end, before: tick < start })
    }

    /// The song tick the transport is at (the parked place while stopped).
    pub(super) fn song_tick(&self) -> Tick {
        let Some(pos) = self.live.position_at((self.clock)(&self.live), 0) else { return 0 };
        (self.live.origin_ticks() + pos.tick as i64).max(0) as Tick
    }

    /// The scene frame for song tick `tick` in the scene playing now.
    pub(super) fn scene_frame(&self, tick: Tick) -> u64 {
        let rate = self.live.timing().sample_rate.max(1);
        let (frames, _) = self.live.loop_size();
        let at = self.project.tempo.tick_to_frame(tick, rate) as i64 - self.live.origin_frames();
        if frames == 0 { at.max(0) as u64 } else { at.rem_euclid(frames as i64) as u64 }
    }

    /// While a lead-in plays and the song has reached the range, swaps in the range's own scene (the same frame modulo its length, so
    /// no seam). After the range with it on, once the song wraps to its start, goes into the lead-in.
    pub(super) fn follow_region(&mut self, wrapped: bool) {
        let tick = self.song_tick();
        let source = self.source();
        let want = self.region_for(&source, tick);
        let have = self.live.region();
        let reached = have.is_some_and(|r| r.before) && want.is_some_and(|r| !r.before);
        let entered = wrapped && have.is_none() && want.is_some();
        if reached || entered {
            self.live.set_region(want);
            let result = self.live.set_source(&self.project, self.store.as_ref(), &self.registry, &source);
            if entered {
                self.live.locate(self.scene_frame(tick));
            }
            self.last_frame = None;
            self.note(result);
        }
    }
}

/// A typed position as ticks from the start, counted from bar 1: `bar`, `bar.beat`, `bar, beat B`, or a fraction of a bar the way a clip
/// position reads, `bar + 9/16` (also `bar 2 + 9/16 of a bar`). The fraction has to land on a tick.
fn parse_position(text: &str) -> Result<Tick, CoreError> {
    let bad = || CoreError::Invalid(format!("type a bar, bar.beat or bar + 3/16, from 1 (not \u{201c}{}\u{201d})", text.trim()));
    let t = text.trim().to_ascii_lowercase();
    let t = t.strip_prefix("bar").unwrap_or(&t).trim();
    let t = t.strip_suffix("of a bar").unwrap_or(t).trim();
    let num = |s: &str| s.trim().parse::<u64>().map_err(|_| bad());
    let tpb = u64::from(TICKS_PER_BEAT);
    let (bar, past) = if let Some((a, f)) = t.split_once('+') {
        let (p, q) = f.split_once('/').ok_or_else(bad)?;
        let (p, q) = (num(p)?, num(q)?);
        if q == 0 || p >= q || !(p * BAR_TICKS).is_multiple_of(q) {
            return Err(bad());
        }
        (num(a)?, p * BAR_TICKS / q)
    } else if let Some((a, b)) = t.split_once(',') {
        let b = b.trim().strip_prefix("beat").ok_or_else(bad)?;
        let beat = num(b)?;
        if beat == 0 || beat > u64::from(BAR) {
            return Err(bad());
        }
        (num(a)?, (beat - 1) * tpb)
    } else if let Some((a, b)) = t.split_once('.') {
        let beat = num(b)?;
        if beat == 0 || beat > u64::from(BAR) {
            return Err(bad());
        }
        (num(a)?, (beat - 1) * tpb)
    } else {
        (num(t)?, 0)
    };
    if bar == 0 || bar > 10_000 {
        return Err(bad());
    }
    Ok((bar - 1) * BAR_TICKS + past)
}

/// The words for a range set or dragged out: "Loop bar 2 to bar 2 + 1/12".
pub fn loop_range_text(start: Tick, end: Tick) -> String {
    format!("Loop {} to {}", position_label(start), position_label(end))
}

/// A position as `(bar, beat or None on the bar line)` when it is on a beat, else `(bar, Some(fraction text))`.
fn split(ticks: Tick) -> (u64, Option<String>) {
    let tpb = u64::from(TICKS_PER_BEAT);
    let (bar, rest) = (ticks / BAR_TICKS + 1, ticks % BAR_TICKS);
    if rest == 0 {
        (bar, None)
    } else if rest.is_multiple_of(tpb) {
        (bar, Some(format!(".{}", rest / tpb + 1)))
    } else {
        let g = gcd(rest, BAR_TICKS);
        (bar, Some(format!(" + {}/{}", rest / g, BAR_TICKS / g)))
    }
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Ticks from the start as `bar 2`, `bar 2.3` (a beat in) or `bar 2 + 9/16` (a fraction of a bar in), from 1.
pub fn position_label(ticks: Tick) -> String {
    format!("bar {}", position_text(ticks))
}

/// The text a typed loop field starts with: `2`, `2.3` or `2 + 9/16` (what [`parse_position`] reads back).
pub fn position_text(ticks: Tick) -> String {
    match split(ticks) {
        (bar, None) => bar.to_string(),
        (bar, Some(rest)) => format!("{bar}{rest}"),
    }
}

impl Session {
    /// Puts the transport at song tick `tick`, in the scene for there (the range's, a lead-in, or the whole song).
    pub(super) fn locate_song(&mut self, tick: Tick) {
        let source = self.source();
        let want = self.region_for(&source, tick);
        if want != self.live.region() {
            self.live.set_region(want);
            let result = self.live.set_source(&self.project, self.store.as_ref(), &self.registry, &source);
            self.note(result);
        }
        self.live.locate(self.scene_frame(tick));
    }
}
