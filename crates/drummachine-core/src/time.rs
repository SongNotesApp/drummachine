//! Ticks, tempo and the conversion to frames.
//!
//! Everything musical is stored in ticks (960 per beat), so a tempo change keeps every hit on the grid. Frames come from ticks through
//! the tempo, one conversion per event with no accumulation, so a long timeline never drifts.

use crate::error::{CoreError, invalid};
use serde::{Deserialize, Serialize};

/// Ticks in one beat. 960 divides evenly by every grid the app offers, triplets included.
pub const TICKS_PER_BEAT: u32 = 960;

/// A position or length in ticks.
pub type Tick = u64;

/// The transport clock's speed. It scales the clock for everything; sounds keep their pitch and length unless an instrument follows
/// the tempo.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Tempo {
    pub bpm: f64,
}

impl Tempo {
    pub const MIN_BPM: f64 = 20.0;
    pub const MAX_BPM: f64 = 400.0;

    /// A tempo between [`Tempo::MIN_BPM`] and [`Tempo::MAX_BPM`].
    pub fn new(bpm: f64) -> Result<Tempo, CoreError> {
        let t = Tempo { bpm };
        t.check()?;
        Ok(t)
    }

    pub(crate) fn check(&self) -> Result<(), CoreError> {
        if !self.bpm.is_finite() || self.bpm < Self::MIN_BPM || self.bpm > Self::MAX_BPM {
            return Err(invalid(format!("the tempo {} must be between {} and {} BPM", self.bpm, Self::MIN_BPM, Self::MAX_BPM)));
        }
        Ok(())
    }

    /// The frame a tick falls on, rounded to the nearest frame.
    pub fn tick_to_frame(&self, tick: Tick, sample_rate: u32) -> u64 {
        (tick as f64 * 60.0 * f64::from(sample_rate) / (self.bpm * f64::from(TICKS_PER_BEAT))).round() as u64
    }

    /// The tick a frame falls on, rounded to the nearest tick.
    pub fn frame_to_tick(&self, frame: u64, sample_rate: u32) -> Tick {
        (frame as f64 * self.bpm * f64::from(TICKS_PER_BEAT) / (60.0 * f64::from(sample_rate))).round() as Tick
    }
}

impl Default for Tempo {
    fn default() -> Self {
        Tempo { bpm: 120.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_beat_is_a_known_number_of_frames() {
        let t = Tempo::new(120.0).unwrap();
        assert_eq!(t.tick_to_frame(960, 48_000), 24_000);
        assert_eq!(t.tick_to_frame(0, 48_000), 0);
        assert_eq!(t.tick_to_frame(240, 48_000), 6_000);
        assert_eq!(Tempo::new(60.0).unwrap().tick_to_frame(960, 44_100), 44_100);
    }

    #[test]
    fn tempo_scales_the_clock_not_the_ticks() {
        let slow = Tempo::new(60.0).unwrap();
        let fast = Tempo::new(120.0).unwrap();
        assert_eq!(slow.tick_to_frame(3_840, 48_000), 2 * fast.tick_to_frame(3_840, 48_000));
    }

    #[test]
    fn frames_and_ticks_round_trip_on_grid_ticks() {
        let t = Tempo::new(137.5).unwrap();
        for tick in (0..96_000u64).step_by(120) {
            let f = t.tick_to_frame(tick, 48_000);
            assert_eq!(t.frame_to_tick(f, 48_000), tick, "tick {tick}");
        }
    }

    #[test]
    fn a_long_timeline_does_not_drift() {
        // One conversion per event: an hour of 1/16 steps lands on the exact rounded frame, not an accumulated one.
        let t = Tempo::new(133.0).unwrap();
        let tick = 240 * 133 * 4 * 60; // an hour of sixteenths at 133 BPM is 133*60*4 steps
        let exact = (tick as f64 * 60.0 * 48_000.0 / (133.0 * 960.0)).round() as u64;
        assert_eq!(t.tick_to_frame(tick, 48_000), exact);
        assert_eq!(exact, 48_000 * 3_600);
    }

    #[test]
    fn tempo_limits_are_enforced() {
        for bad in [0.0, 19.9, 400.1, f64::NAN, f64::INFINITY, -120.0] {
            assert!(Tempo::new(bad).is_err(), "{bad}");
        }
        assert!(Tempo::new(20.0).is_ok() && Tempo::new(400.0).is_ok());
        assert_eq!(Tempo::default().bpm, 120.0);
    }
}
