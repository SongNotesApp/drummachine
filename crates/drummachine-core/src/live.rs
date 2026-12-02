//! The live side of the core: a project playing through the real-time engine, with presses and the transport.
//!
//! [`Live`] owns the control half of a [`weirdnet_audio_engine::Engine`]. [`Live::new`] also returns the audio half, which goes to a
//! device sink (or a manual sink in a test). Changing the project builds a new looping scene off the audio thread and swaps it in at a
//! block boundary: sounds that are ringing finish, and the transport keeps its place.
//!
//! A pad press is one `Press` command on a lock-free queue: it sounds in the next audio block. A pad's number is its position in the
//! project's key list, which is how the hotkey module counts too.

use crate::content::ContentStore;
use crate::error::{CoreError, invalid};
use crate::hotkeys::{PadEvent, PadId};
use crate::model::{KeyId, Project, Trigger};
use crate::render::{RenderSpec, loop_scene};
use std::collections::BTreeMap;
use weirdnet_audio_engine::{Command, Engine, EngineAudio, EngineOptions, Event, SinkConfig, Timing, engine};
use weirdnet_audio_plugin::Registry;

/// What the engine reported about a key's sound, for the interface to light a pad by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveEvent {
    /// A voice for this key started.
    KeyStarted(KeyId),
    /// A voice for this key ended: it ran out, was released and faded, was stopped or was stolen.
    KeyEnded(KeyId),
    /// A press named a key with no sound in the scene.
    Rejected(KeyId),
}

/// The control half of the live engine for one project.
pub struct Live {
    control: Engine,
    spec: RenderSpec,
    pads: Vec<KeyId>,
    sound_of: BTreeMap<KeyId, u32>,
    gate: BTreeMap<KeyId, bool>,
}

impl Live {
    /// An engine for `config` with no project yet. Hand the [`EngineAudio`] to a sink.
    pub fn new(config: SinkConfig, options: EngineOptions) -> Result<(Live, EngineAudio), CoreError> {
        let (control, audio) = engine(config, options).map_err(|e| invalid(e.to_string()))?;
        let spec = RenderSpec::new(config.sample_rate, config.channels);
        Ok((Live { control, spec, pads: Vec::new(), sound_of: BTreeMap::new(), gate: BTreeMap::new() }, audio))
    }

    pub fn engine(&self) -> &Engine {
        &self.control
    }

    /// Plays `project`'s loop: renders every key's sound, builds the looping scene and swaps it in. Call it again after any change to the
    /// project. On an error nothing changes.
    pub fn set_project(&mut self, project: &Project, store: &dyn ContentStore, registry: &Registry) -> Result<(), CoreError> {
        let (scene, sound_of) = loop_scene(project, store, registry, &self.spec)?;
        self.control.send(Command::SetScene(std::sync::Arc::new(scene))).map_err(|_| invalid("the engine's command queue is full"))?;
        self.pads = project.keys.iter().map(|k| k.id).collect();
        self.gate = project.keys.iter().map(|k| (k.id, k.trigger == Trigger::Gate)).collect();
        self.sound_of = sound_of;
        Ok(())
    }

    /// The key a pad plays.
    pub fn key_of(&self, pad: PadId) -> Option<KeyId> {
        self.pads.get(usize::from(pad.0)).copied()
    }

    /// Presses a key: its sound starts in the next audio block. A key with no instrument does nothing. Gate keys play until released.
    pub fn press(&self, key: KeyId) -> bool {
        let Some(&sound) = self.sound_of.get(&key) else { return false };
        let gated = self.gate.get(&key).copied().unwrap_or(false);
        self.control.send(Command::Press { sound, gain: 1.0, gated, tag: key.0 }).is_ok()
    }

    /// Releases a key: a gate key fades out, a one-shot plays on.
    pub fn release(&self, key: KeyId) -> bool {
        self.control.send(Command::Release { tag: key.0 }).is_ok()
    }

    /// Acts on what the hotkey tracker or a touch reports.
    pub fn pad_event(&self, event: PadEvent) {
        match event {
            PadEvent::Press(pad) => {
                if let Some(key) = self.key_of(pad) {
                    self.press(key);
                }
            }
            PadEvent::Release(pad) => {
                if let Some(key) = self.key_of(pad) {
                    self.release(key);
                }
            }
            PadEvent::Panic => self.panic(),
        }
    }

    /// Starts the loop from where it stopped.
    pub fn play(&self) {
        let _ = self.control.send(Command::Play);
    }

    /// Stops the loop where it is. Ringing sounds finish, and pads still sound.
    pub fn pause(&self) {
        let _ = self.control.send(Command::Pause);
    }

    /// Stops the loop and returns to its start.
    pub fn stop(&self) {
        let _ = self.control.send(Command::Pause);
        let _ = self.control.send(Command::Locate(0));
    }

    /// All sound off.
    pub fn panic(&self) {
        let _ = self.control.send(Command::Panic);
    }

    /// Master volume, linear.
    pub fn set_gain(&self, gain: f32) {
        let _ = self.control.send(Command::SetGain(gain));
    }

    /// The clock as of the last audio block.
    pub fn timing(&self) -> Timing {
        self.control.timing()
    }

    /// Reads what the audio thread reported since the last call. Retired scenes are dropped here, off the audio thread.
    pub fn poll(&self, out: &mut Vec<LiveEvent>) {
        while let Some(e) = self.control.poll_event() {
            let key = |tag: u32| KeyId(tag);
            match e {
                Event::SceneRetired(scene) => drop(scene),
                Event::VoiceStarted { tag } => out.push(LiveEvent::KeyStarted(key(tag))),
                Event::VoiceEnded { tag } => out.push(LiveEvent::KeyEnded(key(tag))),
                Event::Rejected { tag } => {
                    if tag != weirdnet_audio_engine::NO_TAG {
                        out.push(LiveEvent::Rejected(key(tag)));
                    }
                }
            }
        }
    }
}
