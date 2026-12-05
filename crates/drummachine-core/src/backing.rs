//! The backing track: one imported WAV that plays under the arrangement and the song, in step with their transport.
//!
//! The engine plays scenes, not streams, so the track is cut into short pieces ([`CHUNK_MS`]) that sit in the scene end to end, one event
//! each. Moving the playhead lands in the middle of a piece: the next piece starts within [`CHUNK_MS`] of it, so a seek is heard at once,
//! and Play, Stop and Locate need nothing of their own. The track plays at its own speed (it is never stretched): the song's tempo is
//! what moves to it (see `tempo`). `offset_ms` moves its start against the transport's start, later when positive.

use crate::content::{ContentRef, ContentStore};
use crate::error::{CoreError, invalid};
use crate::render::RenderSpec;
use crate::time::Tempo;
use serde::{Deserialize, Serialize};
use weirdnet_audio_engine::SceneEvent;
use weirdnet_media::waveform::Waveform;

/// How long each piece of the track in the scene is, in milliseconds.
pub const CHUNK_MS: u64 = 50;
/// The most the start can be moved either way, in milliseconds.
pub const MAX_OFFSET_MS: f64 = 60_000.0;
/// The loudest the track plays, as a multiple of its own level.
pub const MAX_GAIN: f32 = 2.0;

fn one() -> f32 {
    1.0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_one(v: &f32) -> bool {
    *v == 1.0
}

/// The backing track of a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backing {
    /// What it is called (its file's name).
    pub name: String,
    /// The WAV, in the project's audio store.
    pub source: ContentRef,
    /// Where it starts against the start of the transport, in milliseconds: later when positive, earlier (its first part is skipped) when
    /// negative. For lining its first downbeat up with a bar.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset_ms: f64,
    /// Its volume, 1 being its own level.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gain: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub muted: bool,
    /// Whether Export WAV and the other exports mix it in. Off unless chosen.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub export: bool,
}

impl Backing {
    pub fn new(name: &str, source: ContentRef) -> Backing {
        Backing { name: name.to_string(), source, offset_ms: 0.0, gain: 1.0, muted: false, export: false }
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if !self.offset_ms.is_finite() || self.offset_ms.abs() > MAX_OFFSET_MS {
            return Err(invalid(format!("the backing track's start moves by at most {MAX_OFFSET_MS} ms")));
        }
        if !self.gain.is_finite() || !(0.0..=MAX_GAIN).contains(&self.gain) {
            return Err(invalid(format!("the backing track's volume is between 0 and {MAX_GAIN}")));
        }
        Ok(())
    }

    /// Whether it sounds at all (it is not muted).
    pub fn sounds(&self) -> bool {
        !self.muted && self.gain > 0.0
    }

    /// The offset in frames at `rate`.
    pub fn offset_frames(&self, rate: u32) -> i64 {
        (self.offset_ms * f64::from(rate) / 1000.0).round() as i64
    }
}

/// The track under the loop strip (the Loop and Newest pass views): where in the song it starts, and whether it runs on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderLoop {
    /// The song frame (against the start of the transport, as in the arrangement) heard at the loop's start.
    pub from_frame: u64,
    /// Repeat the same stretch of the track under every trip around the loop; else it runs on, a new stretch each trip, until it ends
    /// (then from `from_frame` again).
    pub repeat: bool,
}

/// The most trips around the loop one run of the track spans (a longer run starts over sooner).
pub const MAX_RUN_TRIPS: u64 = 2048;

/// The track in the render format, cut into pieces, ready to go into a scene.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub source: ContentRef,
    pub rate: u32,
    pub channels: u16,
    /// Its length in frames.
    pub frames: u64,
    chunks: Vec<Waveform>,
    whole: Waveform,
}

impl Prepared {
    /// Reads the track from `store` and converts it to `spec`.
    pub fn load(backing: &Backing, store: &dyn ContentStore, spec: &RenderSpec) -> Result<Prepared, CoreError> {
        let whole = crate::render::convert(Waveform::from_wav(&store.get(&backing.source)?)?, spec)?;
        let size = chunk_frames(spec.sample_rate);
        let frames = whole.frames();
        let chunks = (0..frames.div_ceil(size)).map(|i| whole.slice_frames(i * size, ((i + 1) * size).min(frames))).collect();
        Ok(Prepared { source: backing.source, rate: spec.sample_rate, channels: spec.channels, frames: frames as u64, chunks, whole })
    }

    /// Whether this is the track `backing` names, in `spec`'s format.
    pub fn is_for(&self, backing: &Backing, spec: &RenderSpec) -> bool {
        self.source == backing.source && self.rate == spec.sample_rate && self.channels == spec.channels
    }

    /// The frame, against the start of the transport, where the track ends.
    pub fn end_frame(&self, backing: &Backing) -> u64 {
        (self.frames as i64 + backing.offset_frames(self.rate)).max(0) as u64
    }

    /// The whole track, in the render format.
    pub fn whole(&self) -> &Waveform {
        &self.whole
    }

    /// The sounds and events that play the track in a scene, within `loop_frames` frames. The sound numbers start at `first_sound`: append
    /// the sounds to the scene's after the keys'. Nothing when the track is muted.
    pub fn scene_parts(&self, backing: &Backing, first_sound: u32, loop_frames: u64) -> (Vec<Waveform>, Vec<SceneEvent>) {
        self.scene_parts_from(backing, first_sound, 0, loop_frames)
    }

    /// Like [`Prepared::scene_parts`], with song frame `from` at the scene's start (what plays under the loop strip).
    pub fn scene_parts_from(&self, backing: &Backing, first_sound: u32, from: u64, loop_frames: u64) -> (Vec<Waveform>, Vec<SceneEvent>) {
        self.scene_parts_window(backing, first_sound, from as i64, 0, loop_frames as i64)
    }

    /// The pieces of the track that fall in scene frames `[lo, hi)`, with song frame `shift` at scene frame 0 (song = scene + `shift`;
    /// `shift` may be negative): what plays over one stretch of a scene. Pieces are trimmed to the window, so windows side by side
    /// join without a seam.
    pub fn scene_parts_window(&self, backing: &Backing, first_sound: u32, shift: i64, lo: i64, hi: i64) -> (Vec<Waveform>, Vec<SceneEvent>) {
        let (mut sounds, mut events) = (Vec::new(), Vec::new());
        if !backing.sounds() || hi <= lo {
            return (sounds, events);
        }
        let size = chunk_frames(self.rate) as i64;
        let offset = backing.offset_frames(self.rate) - shift;
        for (i, chunk) in self.chunks.iter().enumerate() {
            let (start, end) = (i as i64 * size + offset, (i as i64 + 1) * size + offset);
            if end <= lo || start >= hi {
                continue;
            }
            // a piece that starts before the window or runs past it is trimmed to it
            let (cut_front, cut_back) = ((lo - start).max(0), (end - hi).max(0));
            let len = chunk.frames() as i64;
            let wave = if cut_front == 0 && cut_back == 0 {
                chunk.clone()
            } else {
                chunk.slice_frames(cut_front as usize, (len - cut_back).max(0) as usize)
            };
            if wave.is_empty() {
                continue;
            }
            events.push(SceneEvent::new(start.max(lo) as u64, first_sound + sounds.len() as u32).with_gain(backing.gain));
            sounds.push(wave);
        }
        (sounds, events)
    }
}

fn chunk_frames(rate: u32) -> usize {
    (u64::from(rate) * CHUNK_MS / 1000).max(1) as usize
}

/// The track's length against the transport's start in ticks, rounded up to a whole bar, at `tempo`: how long the song has to be to
/// play it to its end.
pub fn span_ticks(prepared: &Prepared, backing: &Backing, tempo: Tempo) -> u64 {
    let ticks = tempo.frame_to_tick(prepared.end_frame(backing), prepared.rate);
    ticks.div_ceil(crate::model::BAR_TICKS) * crate::model::BAR_TICKS
}
