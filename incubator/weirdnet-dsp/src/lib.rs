//! Weirdnet DSP building blocks. Pure functions and small state machines over `f32` slices: no I/O, no allocation in the
//! per-block paths ([`Biquad::process`], [`MultiBiquad::process_interleaved`], the fades and the level helpers).
//!
//! * [`level`]: dB and linear conversion, peak and RMS.
//! * [`fade`]: fade curves and in-place fades on interleaved audio.
//! * [`biquad`]: RBJ-cookbook biquad filters (low-pass, high-pass, band-pass, peaking) with a frequency-response check.
//!
//! The time-stretch and pitch-shift front ends join here in the plan's P5 and P5b.

pub mod biquad;
pub mod fade;
pub mod level;

pub use biquad::{Biquad, BiquadCoeffs, DspError, FilterKind, MultiBiquad};
pub use fade::{FadeCurve, fade_in, fade_out};
pub use level::{db_to_linear, linear_to_db, peak, rms};
