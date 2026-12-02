//! SongNotes drum machine core: everything the app does, with no UI and no platform code.
//!
//! The model (Project, Instrument, Loop, Timeline, Tempo) arrives in P2. Today it holds the [`hotkeys`] input rules.

pub mod hotkeys;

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
