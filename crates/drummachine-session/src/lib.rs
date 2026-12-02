//! The drum machine's session: the live project, hot keys, lit pads, recording, passes, editing, files and export, as plain tested
//! Rust with no window and no audio device. [`session::Session`] is what the desktop window and the phone bridge both drive;
//! [`layout`] holds the pad-grid and loop-strip sizing rules. The shells (GPUI on desktop, Flutter on Android) only forward events
//! and draw.

pub mod layout;
pub mod session;
