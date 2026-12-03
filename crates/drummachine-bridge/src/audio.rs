//! Opening the output and starting the live engine.

use drummachine_core::{ContentStore, CoreError, Live, Project};
use weirdnet_audio_engine::{AudioSink, CpalSink, EngineOptions, SinkConfig, SinkHandle};
use weirdnet_audio_plugin::Registry;

/// A started output: keep it alive for the sound to play.
pub struct Audio {
    _handle: Option<SinkHandle>,
    pub description: String,
    pub sample_rate: u32,
}

/// Plays `project` through the default output device, or through nothing when `silent` (tests and machines without a device).
pub fn start(silent: bool, project: &Project, store: &dyn ContentStore) -> Result<(Live, Audio), CoreError> {
    let io = |e: weirdnet_audio_engine::SinkError| CoreError::Io(std::io::Error::other(e.to_string()));
    let mut sink = (!silent).then(CpalSink::new);
    let mut config = match &sink {
        Some(s) => s.default_config().map_err(io)?,
        None => SinkConfig::new(48_000, 2),
    };
    if config.channels > 2 {
        config.channels = 2;
    }
    let (mut live, audio) = Live::new(config, EngineOptions::default())?;
    live.set_project(project, store, &Registry::with_builtins())?;
    let (handle, description, actual) = match sink.as_mut() {
        Some(s) => {
            let h = s.start(config, audio.into_render()).map_err(io)?;
            let (d, c) = (h.description().to_string(), h.config());
            (Some(h), d, c)
        }
        None => (None, "no audio output".to_string(), config),
    };
    Ok((live, Audio { _handle: handle, description, sample_rate: actual.sample_rate }))
}
