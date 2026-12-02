//! The audio output boundary of the engine.
//!
//! * [`AudioSink`]: starts a stream and calls a render function from the device's audio thread. Everything above the sink is platform-free;
//!   a device backend is one implementation of this trait.
//! * [`ManualSink`]: a sink with no device, driven by the caller (`render_block`). It makes engine code deterministic to test.
//! * `CpalSink` (feature `cpal`): the real device.
//! * [`WaveformPlayer`]: renders one [`weirdnet_waveform::Waveform`] with play, pause, seek, loop and gain, for the first sound out of the
//!   speakers and as the reference for what a voice does.
//!
//! The render function runs on the audio thread: it must not block, lock, or allocate. [`WaveformPlayer`] follows that rule and its tests
//! check what can be checked (the callback only reads shared atomics and the sample buffer it owns).

mod manual;
mod player;
mod sink;

#[cfg(feature = "cpal")]
mod cpal_sink;

pub use manual::ManualSink;
pub use player::{PlayerControl, PlayerError, WaveformPlayer};
pub use sink::{AudioSink, RenderFn, SinkConfig, SinkError, SinkHandle, SinkStats};

#[cfg(feature = "cpal")]
pub use cpal_sink::CpalSink;
