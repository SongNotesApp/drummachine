//! The loop (cycle) range on the arrangement and song rulers, rewinding, and clearing the loop strip.
//!
//! A range is saved with the project, one for the arrangement and one for the song. While it is on, playback in that view goes from
//! its end back to its start without a seam (see [`drummachine_core::render::looping_scene_region`]): starting ahead of it plays into
//! it and then goes round; starting after it plays to the song's end, wraps to the start and then goes round. Turning it off keeps the
//! range. Setting, moving, typing and toggling it are each one Undo.

use super::{Session, View};
use drummachine_core::CoreError;
use drummachine_core::model::LoopRange;
use drummachine_core::render::{LoopSource, SceneRegion};
use drummachine_core::time::Tick;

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

    /// Sets the loop range of the view showing to beats `[start, end)` and turns it on (one Undo). The two may come in either order; a
    /// range is at least a beat long.
    pub fn set_loop_range(&mut self, start: u32, end: u32) -> Result<(), CoreError> {
        let Some(view) = self.range_view() else { return Ok(()) };
        let (a, b) = (start.min(end), start.max(end).max(start.min(end) + 1));
        let want = LoopRange { start_beats: a, end_beats: b, on: true };
        if self.range_of(view) == want {
            return Ok(());
        }
        self.edit(RANGE, |s| {
            *s.range_mut(view) = want;
            Ok(())
        })?;
        self.message = Some(format!("Loop {} to {}", position_label(a), position_label(b)));
        Ok(())
    }

    /// Sets where the range starts, as typed: `bar` or `bar.beat`, counted from 1. Keeps its end (or moves it a bar on, when the start
    /// would pass it).
    pub fn type_loop_start(&mut self, text: &str) -> Result<(), CoreError> {
        let Some(r) = self.loop_range() else { return Ok(()) };
        let start = parse_position(text)?;
        let end = if r.end_beats > start { r.end_beats } else { start + BAR };
        self.set_loop_range(start, end)
    }

    /// Sets where the range ends, as typed (`bar` or `bar.beat`: the bar line or beat it stops at). Keeps its start.
    pub fn type_loop_end(&mut self, text: &str) -> Result<(), CoreError> {
        let Some(r) = self.loop_range() else { return Ok(()) };
        let end = parse_position(text)?;
        if end <= r.start_beats {
            return Err(CoreError::Invalid(format!("the loop has to end after it starts ({})", position_label(r.start_beats))));
        }
        self.set_loop_range(r.start_beats, end)
    }

    /// Turns the view's loop range on or off (one Undo), keeping it. With none set, makes one four bars long from the bar the playhead is in.
    pub fn toggle_loop_range(&mut self) -> Result<(), CoreError> {
        let Some(view) = self.range_view() else {
            self.message = Some("The loop range is on the arrangement and song rulers".into());
            return Ok(());
        };
        let mut r = self.range_of(view);
        if r.end_beats <= r.start_beats {
            let bar = self.playhead_beats().map_or(0, |b| (b.max(0.0) as u32) / BAR);
            r = LoopRange { start_beats: bar * BAR, end_beats: (bar + DEFAULT_BARS) * BAR, on: false };
        }
        r.on = !r.on;
        self.edit(RANGE, |s| {
            *s.range_mut(view) = r;
            Ok(())
        })?;
        self.message =
            Some(if r.on { format!("Looping {} to {}", position_label(r.start_beats), position_label(r.end_beats)) } else { "Loop off".into() });
        Ok(())
    }

    /// Where rewind goes, in beats: the start of the loop range when it is set and on, else the song's start.
    pub fn rewind_target(&self) -> u32 {
        self.loop_range().and_then(|r| r.active_ticks().map(|_| r.start_beats)).unwrap_or(0)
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
        self.seek_beats(f64::from(self.rewind_target()));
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

/// `bar` or `bar.beat` from 1 as beats from the start.
fn parse_position(text: &str) -> Result<u32, CoreError> {
    let bad = || CoreError::Invalid(format!("type a bar, or bar.beat, from 1 (not \u{201c}{}\u{201d})", text.trim()));
    let (bar, beat) = match text.trim().split_once('.') {
        Some((a, b)) => (a.trim().parse::<u32>().map_err(|_| bad())?, b.trim().parse::<u32>().map_err(|_| bad())?),
        None => (text.trim().parse::<u32>().map_err(|_| bad())?, 1),
    };
    if bar == 0 || beat == 0 || beat > BAR || bar > 10_000 {
        return Err(bad());
    }
    Ok((bar - 1) * BAR + beat - 1)
}

/// Beats from the start as `bar` (on a bar line) or `bar.beat`, from 1.
pub fn position_label(beats: u32) -> String {
    let (bar, beat) = (beats / BAR + 1, beats % BAR + 1);
    if beat == 1 { format!("bar {bar}") } else { format!("bar {bar}.{beat}") }
}

/// The text a typed loop field starts with: `bar` or `bar.beat`.
pub fn position_text(beats: u32) -> String {
    let (bar, beat) = (beats / BAR + 1, beats % BAR + 1);
    if beat == 1 { bar.to_string() } else { format!("{bar}.{beat}") }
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
