//! Audio plugins: a plugin takes a [`weirdnet_waveform::Waveform`] and typed parameters and returns a new waveform or an error.
//!
//! * [`Plugin`] and [`ParamSpec`]: what a plugin is and which parameters it takes (kind, range, default, unit).
//! * [`ParamValues`]: the values for one use of a plugin. [`ParamSpec`]s validate and resolve them (defaults filled in, unknown names and
//!   out-of-range values rejected), so a plugin only ever sees complete, valid values.
//! * [`Registry`]: plugins by id. [`Registry::with_builtins`] has `weirdnet.gain`, `weirdnet.levels` and `weirdnet.frequencies`.
//! * [`apply_chain`]: runs [`PluginInstance`]s in order; the error says which step failed. [`chain_cache_key`] is the BLAKE3 key a cache
//!   uses for the result: source content, plugin ids and versions, resolved parameter values; bypassed steps do not count.
//!
//! Every built-in's defaults are an identity, so a freshly added plugin changes nothing until a parameter moves. Duration and pitch arrive
//! in later phases. Hosting third-party plugin formats is out of scope.

mod chain;
mod error;
mod params;
mod plugin;

pub mod builtin;

pub use chain::{ChainError, PluginInstance, apply_chain, chain_cache_key, waveform_hash};
pub use error::PluginError;
pub use params::{ParamKind, ParamSpec, ParamValue, ParamValues};
pub use plugin::{Plugin, Registry};
