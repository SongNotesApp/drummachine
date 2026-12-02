//! The built-in plugins. Each one's default values leave in-range audio unchanged.

mod frequencies;
mod gain;
mod levels;

pub use frequencies::Frequencies;
pub use gain::Gain;
pub use levels::Levels;
