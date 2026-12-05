//! The drum machine desktop shell. Everything but the window itself is plain Rust and tested: the session (live project, hot keys,
//! lit pads, recording, editing, export) lives in `drummachine-session` and is re-exported here as [`session`] and [`layout`];
//! [`window`] holds the chromeless-window rules and [`audio`] picks the output. The GPUI view (`app`, in the binary) only forwards
//! events and draws.

pub mod audio;
pub mod output_watch;
pub mod version;
pub mod window;

pub use drummachine_session::{layout, session};
