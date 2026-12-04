//! Choosing and starting the audio output.

use drummachine_core::{ContentStore, CoreError, Live, Project};
use weirdnet_audio_engine::{AudioSink, CpalSink, EngineOptions, SinkConfig, SinkHandle};
use weirdnet_audio_plugin::Registry;

/// Where the sound goes, chosen by `DRUMMACHINE_AUDIO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// The platform's default host and device.
    Default,
    /// cpal's native PipeWire host (what the tests use, on a private PipeWire).
    PipeWire,
    /// No device: the window works and is silent.
    None,
    /// No device, but the engine runs on its own clock so the instance can be followed and
    /// recorded through its streams (`DRUMMACHINE_OUTPUT=none`, P6e).
    Clocked,
}

impl Output {
    /// Reads the value of `DRUMMACHINE_AUDIO`: `pipewire`, `none` or anything else for the default.
    pub fn parse(value: Option<&str>) -> Output {
        match value {
            Some("pipewire") => Output::PipeWire,
            Some("none") => Output::None,
            _ => Output::Default,
        }
    }
}

/// A started output: keep it alive for the sound to play.
pub struct Audio {
    _handle: Option<SinkHandle>,
    _clocked: Option<drummachine_live::clocked::Clocked>,
    /// The listen-along tap and mix on the output (none without a device). Take it for the live session.
    pub bus: Option<drummachine_live::bus::Ends>,
    /// What was started, for the status line.
    pub description: String,
    pub sample_rate: u32,
    pub buffer_frames: Option<u32>,
}

/// Opens `output`, builds the live engine for its format and plays `project` through it. `buffer` is the preferred device buffer in frames.
pub fn start(output: Output, buffer: Option<u32>, project: &Project, store: &dyn ContentStore) -> Result<(Live, Audio), CoreError> {
    let io = |e: weirdnet_audio_engine::SinkError| CoreError::Io(std::io::Error::other(e.to_string()));
    let mut sink = match output {
        Output::None | Output::Clocked => None,
        Output::Default => Some(CpalSink::new()),
        #[cfg(target_os = "linux")]
        Output::PipeWire => Some(CpalSink::pipewire().map_err(io)?),
        #[cfg(not(target_os = "linux"))]
        Output::PipeWire => Some(CpalSink::new()),
    };
    let mut config = match &sink {
        Some(s) => s.default_config().map_err(io)?,
        None => SinkConfig::new(48_000, 2),
    };
    // Mono and stereo only; a device that defaults to more channels is asked for stereo.
    if config.channels > 2 {
        config.channels = 2;
    }
    if let Some(b) = buffer {
        config = config.with_buffer_frames(b);
    }
    let (mut live, audio) = Live::new(config, EngineOptions::default())?;
    live.set_project(project, store, &Registry::with_builtins())?;
    let (handle, description, actual, bus) = match sink.as_mut() {
        Some(s) => {
            let (render, ends) = drummachine_live::bus::wrap(audio.into_render(), config.sample_rate, config.channels);
            let h = s.start(config, render).map_err(io)?;
            let (d, c) = (h.description().to_string(), h.config());
            (Some(h), d, c, Some(ends))
        }
        None if output == Output::Clocked => {
            let (render, ends) = drummachine_live::bus::wrap(audio.into_render(), config.sample_rate, config.channels);
            let block = config.buffer_frames.unwrap_or(256);
            let c = drummachine_live::clocked::Clocked::start(render, config.sample_rate, config.channels, block, 0.0);
            let actual = config.with_buffer_frames(block);
            return Ok((
                live,
                Audio {
                    _handle: None,
                    _clocked: Some(c),
                    bus: Some(ends),
                    description: "no device (engine on its own clock)".into(),
                    sample_rate: actual.sample_rate,
                    buffer_frames: actual.buffer_frames,
                },
            ));
        }
        None => (None, "no audio output".to_string(), config, None),
    };
    Ok((live, Audio { _handle: handle, _clocked: None, bus, description, sample_rate: actual.sample_rate, buffer_frames: actual.buffer_frames }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_output_comes_from_the_variable() {
        assert_eq!(Output::parse(Some("pipewire")), Output::PipeWire);
        assert_eq!(Output::parse(Some("none")), Output::None);
        assert_eq!(Output::parse(Some("whatever")), Output::Default);
        assert_eq!(Output::parse(None), Output::Default);
    }

    #[test]
    fn without_a_device_the_project_still_loads_silently() {
        let mut store = drummachine_core::MemoryStore::new();
        let project = drummachine_core::starter::starter_project(&mut store).unwrap();
        let (live, audio) = start(Output::None, Some(256), &project, &store).unwrap();
        assert_eq!(audio.sample_rate, 48_000);
        assert_eq!(audio.description, "no audio output");
        assert!(live.key_of(drummachine_core::hotkeys::PadId(0)).is_some());
    }
}
