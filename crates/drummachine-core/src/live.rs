//! The live side of the core: a project playing through the real-time engine, with presses and the transport.
//!
//! [`Live`] owns the control half of a [`weirdnet_audio_engine::Engine`]. [`Live::new`] also returns the audio half, which goes to a
//! device sink (or a manual sink in a test). Changing the project builds a new looping scene off the audio thread and swaps it in at a
//! block boundary: sounds that are ringing finish, and the transport keeps its place.
//!
//! A pad press is one `Press` command on a lock-free queue: it sounds in the next audio block. A pad's number is its position in the
//! project's key list, which is how the hotkey module counts too.

use crate::backing::Prepared;
use crate::content::ContentStore;
use crate::error::{CoreError, invalid};
use crate::hotkeys::{PadEvent, PadId};
use crate::model::{KeyId, Project, Trigger};
use crate::render::{LoopSource, RenderSpec, SceneRegion, looping_scene_full, looping_scene_region};
use crate::sounds::SoundBank;
use crate::time::Tick;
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
    bank: SoundBank,
    control: Engine,
    spec: RenderSpec,
    pads: Vec<KeyId>,
    sound_of: BTreeMap<KeyId, u32>,
    gate: BTreeMap<KeyId, bool>,
    loop_frames: u64,
    loop_ticks: Tick,
    /// The loop frames where the scene's hits start, sorted (for a follower's drift corrections).
    event_frames: Vec<u64>,
    /// The backing track as last prepared, kept while the project still names it (cutting it up is the slow part).
    backing: Option<Prepared>,
    /// Where the backing track plays from under the loop strip, if it does (see [`Live::set_under_loop`]).
    under_loop: Option<crate::backing::UnderLoop>,
    /// The loop range the arrangement or the song goes round, if any (see [`Live::set_region`]).
    region: Option<SceneRegion>,
    /// The song tick at the scene's frame 0 (see [`crate::render::LoopingScene::origin_ticks`]).
    origin_ticks: i64,
    origin_frames: i64,
    /// The whole song's length in ticks when a range plays (else the loop's).
    song_ticks: Tick,
}

/// Where the loop is, as a press sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopPosition {
    /// The frame inside the loop.
    pub frame: u64,
    /// The same place in ticks, rounded: the loop's ticks spread over its frames.
    pub tick: Tick,
    pub playing: bool,
}

impl Live {
    /// An engine for `config` with no project yet. Hand the [`EngineAudio`] to a sink.
    pub fn new(config: SinkConfig, options: EngineOptions) -> Result<(Live, EngineAudio), CoreError> {
        let (control, audio) = engine(config, options).map_err(|e| invalid(e.to_string()))?;
        let spec = RenderSpec::new(config.sample_rate, config.channels);
        Ok((
            Live {
                bank: SoundBank::standard(),
                control,
                spec,
                pads: Vec::new(),
                sound_of: BTreeMap::new(),
                gate: BTreeMap::new(),
                loop_frames: 0,
                loop_ticks: 0,
                event_frames: Vec::new(),
                backing: None,
                under_loop: None,
                region: None,
                origin_ticks: 0,
                origin_frames: 0,
                song_ticks: 0,
            },
            audio,
        ))
    }

    /// The format the engine renders in.
    pub fn spec(&self) -> RenderSpec {
        self.spec
    }

    pub fn engine(&self) -> &Engine {
        &self.control
    }

    /// Plays `project`'s step loop: see [`Live::set_source`].
    pub fn set_project(&mut self, project: &Project, store: &dyn ContentStore, registry: &Registry) -> Result<(), CoreError> {
        self.set_source(project, store, registry, &LoopSource::Loop)
    }

    /// Plays `source` of `project` in a loop: renders every key's sound, builds the looping scene and swaps it in. Call it again after any
    /// change to the project, and to change what plays (the step loop, a pass, the timeline, or the hits a recording builds on). On an
    /// error nothing changes.
    pub fn set_source(&mut self, project: &Project, store: &dyn ContentStore, registry: &Registry, source: &LoopSource) -> Result<(), CoreError> {
        self.bank.begin();
        self.prepare_backing(project, store)?;
        let (bank, spec, backing) = (&self.bank, self.spec, self.backing.as_ref());
        let mut supply = |key| bank.sound(project, key, store, registry, &spec);
        let looped = match self.region.filter(|_| matches!(source, LoopSource::Timeline | LoopSource::Arrangement)) {
            Some(r) => looping_scene_region(project, &spec, source, &mut supply, backing, r)?,
            None => looping_scene_full(project, &spec, source, &mut supply, backing, self.under_loop)?,
        };
        self.origin_ticks = looped.origin_ticks;
        self.origin_frames = looped.origin_frames;
        self.song_ticks = looped.song_ticks;
        let (scene, sound_of) = (looped.scene, looped.sound_of);
        self.loop_frames = looped.loop_frames;
        self.loop_ticks = looped.loop_ticks;
        let mut frames: Vec<u64> = scene.events().iter().map(|e| e.at).collect();
        frames.dedup(); // the scene keeps its events in time order
        self.event_frames = frames;
        self.control.send(Command::SetScene(std::sync::Arc::new(scene))).map_err(|_| invalid("the engine's command queue is full"))?;
        self.pads = project.keys.iter().map(|k| k.id).collect();
        self.gate = project.keys.iter().map(|k| (k.id, k.trigger == Trigger::Gate)).collect();
        self.sound_of = sound_of;
        Ok(())
    }

    /// The project's backing track in the engine's format, read and cut up the first time and kept after that. `None` when it has none.
    fn prepare_backing(&mut self, project: &Project, store: &dyn ContentStore) -> Result<(), CoreError> {
        let Some(b) = project.backing.as_ref().filter(|b| store.contains(&b.source)) else {
            // none, or its audio is not here (a project followed from another machine): the rest plays without it
            self.backing = None;
            return Ok(());
        };
        if !self.backing.as_ref().is_some_and(|p| p.is_for(b, &self.spec)) {
            self.backing = Some(Prepared::load(b, store, &self.spec)?);
        }
        Ok(())
    }

    /// Puts the backing track under the loop strip from a song position (or takes it away); the next `set_source` builds it.
    pub fn set_under_loop(&mut self, under: Option<crate::backing::UnderLoop>) {
        self.under_loop = under;
    }

    /// Makes the arrangement and the song go round a loop range (or not); the next `set_source` builds it.
    pub fn set_region(&mut self, region: Option<SceneRegion>) {
        self.region = region;
    }

    /// The loop range the next or current scene goes round.
    pub fn region(&self) -> Option<SceneRegion> {
        self.region
    }

    /// The song frame at the playing scene's frame 0.
    pub fn origin_frames(&self) -> i64 {
        self.origin_frames
    }

    /// How long the whole of what plays is, in ticks: the song's length while a range plays, else the loop's.
    pub fn song_ticks(&self) -> Tick {
        self.song_ticks
    }

    /// The song tick at the playing scene's frame 0: a scene position plus this is a song position (0 but for a loop range).
    pub fn origin_ticks(&self) -> i64 {
        self.origin_ticks
    }

    /// How long the backing track is, in frames, once it has been prepared (the first `set_source` with it).
    pub fn backing_frames(&self) -> Option<u64> {
        self.backing.as_ref().map(|p| p.frames)
    }

    /// How many stretched sounds are still being made in the background (follow-tempo instruments after a tempo change).
    pub fn stretch_pending(&self) -> usize {
        self.bank.pending()
    }

    /// True once when the background stretches the last `set_source` waited for are done: call `set_source` again to hear them.
    pub fn poll_stretch(&self) -> bool {
        self.bank.poll_ready()
    }

    /// The sound bank, for its numbers.
    pub fn bank(&self) -> &SoundBank {
        &self.bank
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

    /// Moves the transport to `frame` (wrapped into the loop) at the next block, playing on if it plays.
    pub fn locate(&self, frame: u64) {
        let _ = self.control.send(Command::Locate(frame));
    }

    /// Locates to `frame` and plays, both at the next block.
    pub fn play_from(&self, frame: u64) {
        let _ = self.control.send(Command::Locate(frame));
        let _ = self.control.send(Command::Play);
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

impl Live {
    /// The loop frames where the playing scene's hits start, sorted, as of the last `set_source`.
    pub fn event_frames(&self) -> &[u64] {
        &self.event_frames
    }

    /// The loop length in frames and in ticks, as of the last `set_source`.
    pub fn loop_size(&self) -> (u64, Tick) {
        (self.loop_frames, self.loop_ticks)
    }

    /// Where the loop is at engine time `ns` (see `Engine::now_ns`), moved back by `latency_frames` to allow for the delay between a
    /// key going down and the sound being heard. It reads the clock of the last audio block and counts on from there, so the answer is
    /// an estimate good to about a block. `None` before a project is set.
    pub fn position_at(&self, ns: u64, latency_frames: i64) -> Option<LoopPosition> {
        if self.loop_frames == 0 {
            return None;
        }
        let t = self.control.timing();
        let ahead = if t.playing { t.output_frame_at(ns) - t.output_frame as i64 } else { 0 };
        let frame = (t.transport_frame as i64 + ahead.max(0) - latency_frames).rem_euclid(self.loop_frames as i64) as u64;
        let tick = ((frame as u128 * u128::from(self.loop_ticks) + u128::from(self.loop_frames) / 2) / u128::from(self.loop_frames)) as Tick;
        Some(LoopPosition { frame, tick: tick.min(self.loop_ticks.saturating_sub(1)), playing: t.playing })
    }

    /// Whether the key `pad` plays has a sound (a press does something).
    pub fn pad_sounds(&self, pad: PadId) -> bool {
        self.key_of(pad).is_some_and(|k| self.sound_of.contains_key(&k))
    }
}
