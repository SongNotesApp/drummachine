//! SongNotes drum machine core: everything the app does, with no UI and no platform code.
//!
//! * [`model`]: [`Project`], [`Instrument`], [`PatternKey`], the [`Loop`], [`Pass`]es and the [`Timeline`], with their rules.
//! * [`bars`]: bars of the loop strip: cloning one onto the end, and sections moved, saved to the bank or deleted.
//! * [`backing`]: the backing track that plays under the arrangement and the song.
//! * [`tempo`]: the BPM of a sound with a beat, for imports.
//! * [`time`]: ticks (960 a beat) and the [`Tempo`] that turns them into frames.
//! * [`quantize`]: snap to the grid.
//! * [`content`]: audio kept by hash, in memory or in a folder.
//! * [`file`]: the project folder on disk, saved and loaded.
//! * [`render`]: a project to a waveform with the engine's offline mixer, and WAV export.
//! * [`hotkeys`]: the input rules for desktop hot keys.
//! * [`starter`]: the project a new session starts with.
//! * [`live`]: a project playing through the real-time engine: presses, the transport and scene swaps.

pub mod backing;
pub mod bank;
pub mod bars;
pub mod bundle;
pub mod content;
pub mod edit;
pub mod error;
pub mod export;
pub mod file;
pub mod hotkeys;
pub mod live;
pub mod model;
pub mod quantize;
pub mod record;
pub mod render;
pub mod settings;
pub mod sounds;
pub mod starter;
pub mod tempo;
pub mod time;

pub use backing::Backing;
pub use bank::{Arrangement, Clip, SavedId, SavedLoop};
pub use content::{ContentRef, ContentStore, DirStore, MemoryStore};
pub use error::CoreError;
pub use export::ExportFormat;
pub use live::{Live, LiveEvent, LoopPosition};
pub use model::{
    BEATS_PER_BAR, ChainStep, FollowTempo, Hit, Instrument, InstrumentId, KeyId, Loop, Origin, Param, Pass, PassId, PatternKey, Placed, Project,
    RemovedPad, Resnapped, StretchQuality, Timeline, Trigger, extend_last_bar, tile,
};
pub use quantize::{Grid, Quantize, snap};
pub use sounds::SoundBank;
pub use time::{TICKS_PER_BEAT, Tempo, Tick};

/// The crate version, for front ends to show.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_not_empty() {
        assert!(!version().is_empty());
    }
}
