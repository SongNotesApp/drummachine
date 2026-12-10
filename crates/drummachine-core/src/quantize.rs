//! Snap to the grid: a pure function on ticks, applied on the control thread when a press becomes a hit.

use crate::time::{TICKS_PER_BEAT, Tick};
use serde::{Deserialize, Serialize};

/// A grid resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Grid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    /// 1/64: 16 steps a beat, 64 a bar (added 2026-12-10; older builds cannot read a project set to it).
    SixtyFourth,
    EighthTriplet,
    SixteenthTriplet,
}

impl Grid {
    /// Every grid, coarsest first: the order the step resolution is offered in.
    pub const ALL: [Grid; 7] =
        [Grid::Quarter, Grid::Eighth, Grid::Sixteenth, Grid::ThirtySecond, Grid::SixtyFourth, Grid::EighthTriplet, Grid::SixteenthTriplet];

    /// Every grid, longest step first (1/4, 1/8, 1/8T, 1/16, 1/16T, 1/32, 1/64): the order a length is named in.
    pub const BY_SIZE: [Grid; 7] =
        [Grid::Quarter, Grid::Eighth, Grid::EighthTriplet, Grid::Sixteenth, Grid::SixteenthTriplet, Grid::ThirtySecond, Grid::SixtyFourth];

    /// Steps in one beat (a quarter note) at this grid: 1/8 is 2, 1/16 is 4, 1/8T is 3.
    pub fn steps_per_beat(self) -> u8 {
        (u64::from(TICKS_PER_BEAT) / self.ticks()) as u8
    }

    /// The grid with `n` steps per beat, if there is one.
    pub fn from_steps_per_beat(n: u8) -> Option<Grid> {
        Grid::ALL.into_iter().find(|g| g.steps_per_beat() == n)
    }

    /// The usual name: "1/4", "1/8", "1/16", "1/32", "1/64", "1/8T", "1/16T".
    pub fn name(self) -> &'static str {
        match self {
            Grid::Quarter => "1/4",
            Grid::Eighth => "1/8",
            Grid::Sixteenth => "1/16",
            Grid::ThirtySecond => "1/32",
            Grid::SixtyFourth => "1/64",
            Grid::EighthTriplet => "1/8T",
            Grid::SixteenthTriplet => "1/16T",
        }
    }

    /// The grid step in ticks.
    pub fn ticks(self) -> Tick {
        let beat = u64::from(TICKS_PER_BEAT);
        match self {
            Grid::Quarter => beat,
            Grid::Eighth => beat / 2,
            Grid::Sixteenth => beat / 4,
            Grid::ThirtySecond => beat / 8,
            Grid::SixtyFourth => beat / 16,
            Grid::EighthTriplet => beat / 3,
            Grid::SixteenthTriplet => beat / 6,
        }
    }
}

/// How recorded presses snap. The default is on, 1/16, full strength.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quantize {
    pub enabled: bool,
    pub grid: Grid,
    /// 0 to 1: the share of the way a hit moves to the nearest grid tick.
    pub strength: f32,
    /// Snap a gate's length to a multiple of the grid (at least one step) instead of keeping its real length.
    pub snap_length: bool,
}

impl Default for Quantize {
    fn default() -> Self {
        Quantize { enabled: true, grid: Grid::Sixteenth, strength: 1.0, snap_length: false }
    }
}

impl Quantize {
    pub(crate) fn is_valid(&self) -> bool {
        self.strength.is_finite() && (0.0..=1.0).contains(&self.strength)
    }

    fn active(&self) -> bool {
        self.enabled && self.strength > 0.0
    }
}

/// The result of snapping a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapped {
    /// The tick the hit plays on, inside the loop.
    pub tick: Tick,
    /// The press was within half a step before the loop end and wrapped to tick 0 of the next loop.
    pub wrapped: bool,
}

/// Snaps `raw` (a tick inside the loop of `loop_ticks`) to the grid. The nearest grid tick wins and a tie goes to the later one; the
/// strength blends the raw tick toward it. A result at or past the loop end wraps to tick 0. With snapping off, or strength 0, the raw
/// tick is kept.
pub fn snap(raw: Tick, q: &Quantize, loop_ticks: Tick) -> Snapped {
    if !q.active() || loop_ticks == 0 {
        return Snapped { tick: raw.min(loop_ticks.saturating_sub(1)), wrapped: false };
    }
    let g = q.grid.ticks();
    let nearest = (raw + g / 2) / g * g;
    let delta = nearest as i64 - raw as i64;
    let moved = (delta as f64 * f64::from(q.strength)).round() as i64;
    let tick = (raw as i64 + moved) as Tick;
    if tick >= loop_ticks { Snapped { tick: 0, wrapped: true } } else { Snapped { tick, wrapped: false } }
}

/// A gate's length after snapping: the nearest multiple of the grid, at least one step. Unchanged when `snap_length` is off.
pub fn snap_length(len: Tick, q: &Quantize) -> Tick {
    if !q.active() || !q.snap_length {
        return len;
    }
    let g = q.grid.ticks();
    ((len + g / 2) / g).max(1) * g
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOP: Tick = 3_840;

    fn q(grid: Grid, strength: f32) -> Quantize {
        Quantize { enabled: true, grid, strength, snap_length: false }
    }

    #[test]
    fn the_nearest_tick_wins() {
        let sixteenth = q(Grid::Sixteenth, 1.0);
        assert_eq!(snap(100, &sixteenth, LOOP).tick, 0);
        assert_eq!(snap(130, &sixteenth, LOOP).tick, 240);
        assert_eq!(snap(250, &sixteenth, LOOP).tick, 240);
        assert_eq!(snap(1000, &sixteenth, LOOP).tick, 960);
    }

    #[test]
    fn a_tie_goes_to_the_later_tick() {
        let sixteenth = q(Grid::Sixteenth, 1.0);
        assert_eq!(snap(120, &sixteenth, LOOP).tick, 240);
        assert_eq!(snap(119, &sixteenth, LOOP).tick, 0);
        assert_eq!(snap(360, &sixteenth, LOOP).tick, 480);
    }

    #[test]
    fn strength_blends_toward_the_grid() {
        assert_eq!(snap(200, &q(Grid::Sixteenth, 0.5), LOOP).tick, 220);
        assert_eq!(snap(200, &q(Grid::Sixteenth, 1.0), LOOP).tick, 240);
        assert_eq!(snap(200, &q(Grid::Sixteenth, 0.0), LOOP).tick, 200);
    }

    #[test]
    fn off_keeps_the_raw_tick() {
        let off = Quantize { enabled: false, ..Quantize::default() };
        assert_eq!(snap(133, &off, LOOP), Snapped { tick: 133, wrapped: false });
    }

    #[test]
    fn a_press_just_before_the_loop_end_wraps_to_the_next_beat_one() {
        let sixteenth = q(Grid::Sixteenth, 1.0);
        assert_eq!(snap(3_800, &sixteenth, LOOP), Snapped { tick: 0, wrapped: true });
        assert_eq!(snap(3_720, &sixteenth, LOOP), Snapped { tick: 0, wrapped: true }); // exactly half a step before the end
        assert_eq!(snap(3_719, &sixteenth, LOOP), Snapped { tick: 3_600, wrapped: false });
    }

    #[test]
    fn every_grid_step_is_a_whole_number_of_ticks_that_fits_a_beat() {
        for (g, n) in [
            (Grid::Quarter, 1),
            (Grid::Eighth, 2),
            (Grid::Sixteenth, 4),
            (Grid::ThirtySecond, 8),
            (Grid::SixtyFourth, 16),
            (Grid::EighthTriplet, 3),
            (Grid::SixteenthTriplet, 6),
        ] {
            assert_eq!(g.ticks() * n, 960, "{g:?}");
        }
    }

    #[test]
    fn sixty_fourths_snap_to_sixty_ticks() {
        let g = q(Grid::SixtyFourth, 1.0);
        assert_eq!(Grid::SixtyFourth.steps_per_beat(), 16);
        assert_eq!(Grid::from_steps_per_beat(16), Some(Grid::SixtyFourth));
        assert_eq!(snap(89, &g, LOOP).tick, 60);
        assert_eq!(snap(90, &g, LOOP).tick, 120, "a tie goes later");
        assert_eq!(snap(3_810, &g, LOOP), Snapped { tick: 0, wrapped: true });
        assert_eq!(snap(3_809, &g, LOOP).tick, 3_780);
    }

    #[test]
    fn triplets_land_on_thirds_of_a_beat() {
        let t = q(Grid::EighthTriplet, 1.0);
        assert_eq!(snap(330, &t, LOOP).tick, 320);
        assert_eq!(snap(600, &t, LOOP).tick, 640);
    }

    #[test]
    fn gate_length_snaps_to_at_least_one_step_when_asked() {
        let mut quant = q(Grid::Sixteenth, 1.0);
        assert_eq!(snap_length(100, &quant), 100);
        quant.snap_length = true;
        assert_eq!(snap_length(100, &quant), 240);
        assert_eq!(snap_length(500, &quant), 480);
        assert_eq!(snap_length(0, &quant), 240);
    }

    #[test]
    fn snapping_is_idempotent_on_grid_ticks() {
        let sixteenth = q(Grid::Sixteenth, 1.0);
        for t in (0..LOOP).step_by(240) {
            assert_eq!(snap(t, &sixteenth, LOOP).tick, t);
        }
    }

    #[test]
    fn strength_is_validated() {
        assert!(q(Grid::Quarter, 0.5).is_valid());
        assert!(!q(Grid::Quarter, 1.5).is_valid());
        assert!(!q(Grid::Quarter, f32::NAN).is_valid());
    }
}
