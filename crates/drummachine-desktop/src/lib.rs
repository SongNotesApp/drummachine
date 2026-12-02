//! The drum machine desktop shell. Everything but the window itself is plain Rust and tested: [`session::Session`] holds the live
//! project, hot keys and lit pads; [`window`] and [`layout`] hold the chromeless-window and grid rules; [`audio`] picks the output.
//! The GPUI view (`app`, in the binary) only forwards events and draws.

pub mod audio;
pub mod layout;
pub mod session;
pub mod window;
