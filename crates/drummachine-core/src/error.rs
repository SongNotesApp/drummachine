//! The one error type of the core.

use std::fmt;

/// Why a core operation failed.
#[derive(Debug)]
pub enum CoreError {
    /// A project, tempo or parameter that breaks a rule; the text says which.
    Invalid(String),
    /// Audio that is not in the content store.
    MissingContent(String),
    /// Stored bytes that do not hash to their content reference.
    CorruptContent(String),
    /// A project file written by a newer version of the app.
    TooNew {
        found: u32,
        supported: u32,
    },
    Io(std::io::Error),
    Json(serde_json::Error),
    Waveform(weirdnet_media::waveform::WaveformError),
    Plugin(weirdnet_audio_plugin::ChainError),
    Scene(weirdnet_audio_engine::SceneError),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::Invalid(why) => write!(f, "{why}"),
            CoreError::MissingContent(r) => write!(f, "audio {r} is not in the content store"),
            CoreError::CorruptContent(r) => write!(f, "the stored audio {r} does not match its hash"),
            CoreError::TooNew { found, supported } => {
                write!(f, "the project file is version {found}, newer than this app understands ({supported})")
            }
            CoreError::Io(e) => write!(f, "file error: {e}"),
            CoreError::Json(e) => write!(f, "not a readable project: {e}"),
            CoreError::Waveform(e) => write!(f, "{e}"),
            CoreError::Plugin(e) => write!(f, "{e}"),
            CoreError::Scene(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CoreError::Io(e) => Some(e),
            CoreError::Json(e) => Some(e),
            CoreError::Waveform(e) => Some(e),
            CoreError::Plugin(e) => Some(e),
            CoreError::Scene(e) => Some(e),
            _ => None,
        }
    }
}

macro_rules! from {
    ($($ty:ty => $variant:ident),* $(,)?) => {$(
        impl From<$ty> for CoreError {
            fn from(e: $ty) -> Self {
                CoreError::$variant(e)
            }
        }
    )*};
}

from! {
    std::io::Error => Io,
    serde_json::Error => Json,
    weirdnet_media::waveform::WaveformError => Waveform,
    weirdnet_audio_plugin::ChainError => Plugin,
    weirdnet_audio_engine::SceneError => Scene,
}

pub(crate) fn invalid(why: impl Into<String>) -> CoreError {
    CoreError::Invalid(why.into())
}
