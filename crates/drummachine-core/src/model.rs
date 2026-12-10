//! The project model: instruments, pattern keys, the loop, passes, the timeline and the tempo. Plain data that serializes to the
//! project file; behaviour on it lives next to it, and nothing here touches audio or a device.

use crate::content::ContentRef;
use crate::error::{CoreError, invalid};
use crate::quantize::{Grid, Quantize};
use crate::time::{TICKS_PER_BEAT, Tempo, Tick};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The project file version this build writes and reads.
pub const PROJECT_VERSION: u32 = 1;

/// The most pad keys a project may have.
pub const MAX_KEYS: usize = 64;

/// Beats in a bar. The loop is counted in beats; a bar is four of them (4/4) wherever the interface says "bar".
pub const BEATS_PER_BAR: u16 = 4;
/// A bar in ticks.
pub const BAR_TICKS: Tick = BEATS_PER_BAR as Tick * TICKS_PER_BEAT as Tick;

macro_rules! id {
    ($(#[$doc:meta])* $name:ident($ty:ty)) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub $ty);
    };
}

id!(
    /// A sound in the project.
    InstrumentId(u32)
);
id!(
    /// A pad key: a column of the interface.
    KeyId(u32)
);
id!(
    /// One recorded pass of the loop.
    PassId(u32)
);

/// Where a sound came from. Provenance only: the audio is in the content store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Origin {
    Disk(String),
    Url(String),
    Weirdnet(String),
}

/// A plugin parameter value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    Float(f64),
    Bool(bool),
    Choice(String),
}

/// One plugin in a chain, with its parameters (defaults fill the rest).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChainStep {
    pub plugin: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Param>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bypass: bool,
}

impl ChainStep {
    pub fn new(plugin: &str) -> ChainStep {
        ChainStep { plugin: plugin.to_string(), params: BTreeMap::new(), bypass: false }
    }

    pub fn float(mut self, name: &str, value: f64) -> ChainStep {
        self.params.insert(name.to_string(), Param::Float(value));
        self
    }

    pub fn flag(mut self, name: &str, value: bool) -> ChainStep {
        self.params.insert(name.to_string(), Param::Bool(value));
        self
    }

    pub fn choice(mut self, name: &str, value: &str) -> ChainStep {
        self.params.insert(name.to_string(), Param::Choice(value.to_string()));
        self
    }
}

/// How well a follow-tempo instrument is stretched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StretchQuality {
    Fast,
    Good,
    Best,
}

/// An instrument that follows the tempo: its sound is time-stretched by `reference_bpm / bpm`, pitch preserved.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FollowTempo {
    pub reference_bpm: f64,
    pub quality: StretchQuality,
}

/// A sound: audio in the content store and the chain that travels with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub id: InstrumentId,
    pub name: String,
    pub source: ContentRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<ChainStep>,
    /// `None`: the clock scales and the sound keeps its length and pitch (the default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_tempo: Option<FollowTempo>,
}

/// What a press does to the sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Trigger {
    /// Plays the whole sound however long the key is held.
    #[default]
    OneShot,
    /// Plays while the key is held and fades out on release.
    Gate,
}

/// A pad key: one column, playing an instrument through its own chain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternKey {
    pub id: KeyId,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<InstrumentId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<ChainStep>,
    /// The author's suggested key; the player's own bindings live in the local hotkey map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    #[serde(default)]
    pub trigger: Trigger,
}

/// A key struck at a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub key: KeyId,
    /// The tick it plays on (snapped).
    pub at: Tick,
    /// As pressed, kept until the pass is committed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw_at: Option<Tick>,
    /// A gate key's held length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<Tick>,
}

impl Hit {
    pub fn new(key: KeyId, at: Tick) -> Hit {
        Hit { key, at, raw_at: None, length: None }
    }
}

/// The step loop: `length` ticks, each beat cut into `subdivision` steps (default 4 beats of 4, so 16 steps). The length is any whole
/// number of its steps (since 2026-12-10; a loop picked out of another can be one 1/64 step, 60 ticks, or one 1/16T step, 160 ticks).
/// On disk it is still `beats` (rounded up, what older builds read), plus `ticks` only when it is not whole beats, so files from before
/// read exactly as whole beats and a whole-beat loop is written as before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "LoopWire", into = "LoopWire")]
pub struct Loop {
    pub length: Tick,
    pub subdivision: u8,
    pub hits: Vec<Hit>,
}

#[derive(Serialize, Deserialize)]
struct LoopWire {
    beats: u16,
    subdivision: u8,
    hits: Vec<Hit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ticks: Option<Tick>,
}

impl From<LoopWire> for Loop {
    fn from(w: LoopWire) -> Self {
        Loop { length: length_from_wire(w.beats, w.ticks), subdivision: w.subdivision, hits: w.hits }
    }
}

impl From<Loop> for LoopWire {
    fn from(l: Loop) -> Self {
        let (beats, ticks) = length_to_wire(l.length);
        LoopWire { beats, subdivision: l.subdivision, hits: l.hits, ticks }
    }
}

/// A length read from `beats` (whole beats, every file before 2026-12-10) and an optional exact `ticks`.
pub(crate) fn length_from_wire(beats: u16, ticks: Option<Tick>) -> Tick {
    ticks.unwrap_or(u64::from(beats) * u64::from(TICKS_PER_BEAT))
}

/// A length as written: its beats rounded up, and its ticks only when it is not whole beats.
pub(crate) fn length_to_wire(length: Tick) -> (u16, Option<Tick>) {
    let beat = u64::from(TICKS_PER_BEAT);
    (u16::try_from(length.div_ceil(beat)).unwrap_or(u16::MAX), (!length.is_multiple_of(beat)).then_some(length))
}

/// The longest a loop (or a pass, or a saved loop) is: [`Loop::MAX_BEATS`] beats, in ticks.
pub const MAX_LOOP_TICKS: Tick = Loop::MAX_BEATS as Tick * TICKS_PER_BEAT as Tick;

/// A length for messages: "4 beats", "1 beat", or off the beat in the finest grid it is whole steps of: "3 × 1/64", "1 beat + 2 × 1/16T".
pub fn length_text(length: Tick) -> String {
    let beat = u64::from(TICKS_PER_BEAT);
    let (beats, rest) = (length / beat, length % beat);
    let whole = match beats {
        1 => "1 beat".to_string(),
        n => format!("{n} beats"),
    };
    if rest == 0 {
        return whole;
    }
    let part = step_text(rest);
    if beats == 0 { part } else { format!("{whole} + {part}") }
}

/// A length of an arrangement for headers: whole bars "2 bars" or "1 bar"; else the bars and what is left over in the words of
/// [`length_text`]: "2 bars + 3 \u{d7} 1/64", "1 bar + 1 beat + 1/16T", and under a bar just the rest, "3 \u{d7} 1/64". 0 is "empty".
pub fn bars_length_text(length: Tick) -> String {
    let (bars, rest) = (length / crate::model::BAR_TICKS, length % crate::model::BAR_TICKS);
    let whole = match bars {
        0 => String::new(),
        1 => "1 bar".to_string(),
        n => format!("{n} bars"),
    };
    match (bars, rest) {
        (0, 0) => "empty".to_string(),
        (_, 0) => whole,
        (0, r) => length_text(r),
        (_, r) => format!("{whole} + {}", length_text(r)),
    }
}

/// Ticks less than a beat as steps of the coarsest offered grid they are whole steps of: "3 × 1/64", "1/16", "2 × 1/16T".
pub fn step_text(ticks: Tick) -> String {
    let grid = Grid::BY_SIZE.into_iter().find(|g| ticks.is_multiple_of(g.ticks()));
    match grid {
        Some(g) if ticks == g.ticks() => g.name().to_string(),
        Some(g) => format!("{} \u{d7} {}", ticks / g.ticks(), g.name()),
        None => format!("{ticks} ticks"),
    }
}

/// `hits` over a loop of `from` ticks laid over one of `to` ticks: repeated while `to` is longer, cut where it is shorter. Sorted.
pub fn tile(hits: &[Hit], from: Tick, to: Tick) -> Vec<Hit> {
    let mut out = Vec::new();
    if from == 0 {
        return out;
    }
    let mut offset = 0;
    while offset < to {
        for h in hits.iter().filter(|h| h.at < from) {
            let at = h.at + offset;
            if at < to {
                let mut c = *h;
                c.at = at;
                c.raw_at = h.raw_at.map(|r| r + offset);
                out.push(c);
            }
        }
        offset += from;
    }
    out.sort_by_key(|h| (h.at, h.key));
    out.dedup_by(|a, b| a.at == b.at && a.key == b.key);
    out
}

/// `hits` over `from` ticks made `to` ticks long by bars of `bar` ticks: a longer loop keeps everything and fills each new bar with a
/// copy of the last bar (the last whole `bar` before `from`; all of it when it is shorter than a bar); a shorter one is cut. Sorted.
pub fn extend_last_bar(hits: &[Hit], from: Tick, to: Tick, bar: Tick) -> Vec<Hit> {
    let mut out: Vec<Hit> = hits.iter().filter(|h| h.at < from.min(to)).copied().collect();
    if to > from && from > 0 && bar > 0 {
        let start = from.saturating_sub(bar);
        let len = from - start;
        let last: Vec<Hit> = hits.iter().filter(|h| h.at >= start && h.at < from).copied().collect();
        let mut offset = len;
        while start + offset < to {
            for h in &last {
                let at = h.at + offset;
                if at < to {
                    let mut c = *h;
                    c.at = at;
                    c.raw_at = h.raw_at.map(|r| r + offset);
                    out.push(c);
                }
            }
            offset += len;
        }
    }
    out.sort_by_key(|h| (h.at, h.key));
    out.dedup_by(|a, b| a.at == b.at && a.key == b.key);
    out
}

impl Loop {
    pub const MAX_BEATS: u16 = 64;
    /// The most bars a loop can have: [`Loop::MAX_BEATS`] in bars of [`BEATS_PER_BAR`].
    pub const MAX_BARS: u16 = Self::MAX_BEATS / BEATS_PER_BAR;

    /// The loop's length in bars of [`BEATS_PER_BAR`] beats (a fraction for a loop that is not whole bars).
    pub fn bars(&self) -> f64 {
        self.length as f64 / BAR_TICKS as f64
    }

    /// A loop of `beats` whole beats.
    pub fn of_beats(beats: u16, subdivision: u8) -> Self {
        Loop { length: u64::from(beats) * u64::from(TICKS_PER_BEAT), subdivision, hits: Vec::new() }
    }

    /// The beats the loop reaches into: its length in beats, a part beat counted as one (4 for a 16-step loop of 1/16, 1 for one
    /// 1/64 step).
    pub fn beats(&self) -> u16 {
        u16::try_from(self.length.div_ceil(u64::from(TICKS_PER_BEAT))).unwrap_or(u16::MAX)
    }

    /// Its length in beats when that is whole, else None.
    pub fn whole_beats(&self) -> Option<u16> {
        self.length.is_multiple_of(u64::from(TICKS_PER_BEAT)).then(|| self.beats())
    }

    /// Its length in bars when that is whole, else None.
    pub fn whole_bars(&self) -> Option<u16> {
        self.length.is_multiple_of(BAR_TICKS).then(|| u16::try_from(self.length / BAR_TICKS).unwrap_or(u16::MAX))
    }
    /// A step is `960 / subdivision` ticks, so the subdivision must divide 960.
    pub const MAX_SUBDIVISION: u8 = 48;

    pub fn steps(&self) -> u32 {
        u32::try_from(self.length / self.ticks_per_step().max(1)).unwrap_or(u32::MAX)
    }

    pub fn ticks(&self) -> Tick {
        self.length
    }

    pub fn ticks_per_step(&self) -> Tick {
        u64::from(TICKS_PER_BEAT / u32::from(self.subdivision.max(1)))
    }

    /// The step resolution as a note value (1/16 is four steps a beat), when the subdivision is one of the offered grids.
    pub fn resolution(&self) -> Option<Grid> {
        Grid::from_steps_per_beat(self.subdivision)
    }

    /// Steps in one bar of four beats: 16 at 1/16, 32 at 1/32, 12 at 1/8T.
    pub fn steps_per_bar(&self) -> u32 {
        u32::from(self.subdivision) * u32::from(BEATS_PER_BAR)
    }

    /// Checks a loop of `beats` whole beats.
    pub(crate) fn check_shape(beats: u16, subdivision: u8) -> Result<(), CoreError> {
        Self::check_length(u64::from(beats) * u64::from(TICKS_PER_BEAT), subdivision)
    }

    /// Checks a loop `length` ticks long: more than nothing, at most [`Loop::MAX_BEATS`] beats, and whole steps of `subdivision`.
    pub(crate) fn check_length(length: Tick, subdivision: u8) -> Result<(), CoreError> {
        if subdivision == 0 || subdivision > Self::MAX_SUBDIVISION || !TICKS_PER_BEAT.is_multiple_of(u32::from(subdivision)) {
            return Err(invalid(format!(
                "a beat's subdivision must divide {TICKS_PER_BEAT} and be at most {}, not {subdivision}",
                Self::MAX_SUBDIVISION
            )));
        }
        if length == 0 || length > MAX_LOOP_TICKS {
            return Err(invalid(format!("a loop has 1 to {} beats, not {}", Self::MAX_BEATS, length_text(length))));
        }
        let step = u64::from(TICKS_PER_BEAT / u32::from(subdivision));
        if !length.is_multiple_of(step) {
            let grid = Grid::from_steps_per_beat(subdivision).map_or_else(|| format!("{subdivision} a beat"), |g| g.name().to_string());
            return Err(invalid(format!("a loop of {} is not whole {grid} steps: set Bars first", length_text(length))));
        }
        Ok(())
    }
}

/// What removing a pad took with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RemovedPad {
    /// Its steps in the loop.
    pub loop_hits: usize,
    /// Its hits in recorded passes, and how many passes had any. The passes keep their place on the timeline.
    pub pass_hits: usize,
    pub passes: usize,
    /// Its hits in saved loops of the bank.
    pub saved_hits: usize,
    /// Its sound was used by no other pad and left the project (the audio stays in the content store, so undo brings it back).
    pub sound_dropped: bool,
}

/// What changing the step resolution did to the loop's steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Resnapped {
    /// Steps that were not on the new grid and moved to its nearest step.
    pub moved: usize,
    /// Steps that landed where the same pad already had one and became one.
    pub merged: usize,
}

/// One recorded iteration of the loop. Editing a pass edits events, never audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "PassWire", into = "PassWire")]
pub struct Pass {
    pub id: PassId,
    pub hits: Vec<Hit>,
    /// The loop's length while it was recorded, in ticks (on disk `loop_beats` rounded up, plus `loop_ticks` only when it is not
    /// whole beats, as for [`Loop`]).
    pub length: Tick,
    /// A muted pass keeps its place on the timeline and is silent.
    pub muted: bool,
}

#[derive(Serialize, Deserialize)]
struct PassWire {
    id: PassId,
    hits: Vec<Hit>,
    loop_beats: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    muted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    loop_ticks: Option<Tick>,
}

impl From<PassWire> for Pass {
    fn from(w: PassWire) -> Self {
        Pass { id: w.id, hits: w.hits, length: length_from_wire(w.loop_beats, w.loop_ticks), muted: w.muted }
    }
}

impl From<Pass> for PassWire {
    fn from(p: Pass) -> Self {
        let (loop_beats, loop_ticks) = length_to_wire(p.length);
        PassWire { id: p.id, hits: p.hits, loop_beats, muted: p.muted, loop_ticks }
    }
}

impl Pass {
    pub fn ticks(&self) -> Tick {
        self.length
    }

    /// The beats it reaches into (a part beat counted as one).
    pub fn beats(&self) -> u16 {
        u16::try_from(self.length.div_ceil(u64::from(TICKS_PER_BEAT))).unwrap_or(u16::MAX)
    }
}

/// A pass placed on the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub pass: PassId,
    pub start: Tick,
}

/// The passes played in order over time.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline {
    pub passes: Vec<Placed>,
}

/// A whole project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub version: u32,
    pub name: String,
    pub tempo: Tempo,
    /// The pads, independent of the number of steps.
    pub keys: Vec<PatternKey>,
    pub instruments: Vec<Instrument>,
    #[serde(rename = "loop")]
    pub loop_: Loop,
    pub passes: Vec<Pass>,
    pub timeline: Timeline,
    pub quantize: Quantize,
    /// Saved loops (R2b; see `bank`). Older files have none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bank: Vec<crate::bank::SavedLoop>,
    /// Saved loops lined up on bars (R2b).
    #[serde(default, skip_serializing_if = "crate::bank::Arrangement::is_empty")]
    pub arrangement: crate::bank::Arrangement,
    /// The backing track that plays under the arrangement and the song (see `backing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backing: Option<crate::backing::Backing>,
    /// The loop (cycle) range on the arrangement ruler. Older files have none.
    #[serde(default, skip_serializing_if = "LoopRange::is_unset")]
    pub arrangement_loop: LoopRange,
    /// The loop (cycle) range on the song (timeline) ruler. Older files have none.
    #[serde(default, skip_serializing_if = "LoopRange::is_unset")]
    pub timeline_loop: LoopRange,
}

/// A DAW-style loop range on a song ruler, in ticks from the song's start: playback in that view goes from `end` back to `start` while it
/// is `on`. Turning it off keeps the range. Its ends may fall on a fraction of a beat (the arrangement's division, t159u). Files keep
/// `start_beats`/`end_beats` (what older builds read; the start rounded down, the end up) and add `start_ticks`/`end_ticks` only for an
/// end off the beat; files from before read as whole beats, exactly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "LoopRangeWire", into = "LoopRangeWire")]
pub struct LoopRange {
    pub start: Tick,
    pub end: Tick,
    pub on: bool,
}

#[derive(Serialize, Deserialize)]
struct LoopRangeWire {
    #[serde(default)]
    start_beats: u32,
    #[serde(default)]
    end_beats: u32,
    #[serde(default)]
    on: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_ticks: Option<Tick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end_ticks: Option<Tick>,
}

impl From<LoopRangeWire> for LoopRange {
    fn from(w: LoopRangeWire) -> Self {
        let tpb = u64::from(TICKS_PER_BEAT);
        LoopRange {
            start: w.start_ticks.unwrap_or(u64::from(w.start_beats) * tpb),
            end: w.end_ticks.unwrap_or(u64::from(w.end_beats) * tpb),
            on: w.on,
        }
    }
}

impl From<LoopRange> for LoopRangeWire {
    fn from(r: LoopRange) -> Self {
        let tpb = u64::from(TICKS_PER_BEAT);
        let off = |t: Tick| (!t.is_multiple_of(tpb)).then_some(t);
        LoopRangeWire {
            start_beats: u32::try_from(r.start / tpb).unwrap_or(u32::MAX),
            end_beats: u32::try_from(r.end.div_ceil(tpb)).unwrap_or(u32::MAX),
            on: r.on,
            start_ticks: off(r.start),
            end_ticks: off(r.end),
        }
    }
}

impl LoopRange {
    /// A range of whole beats.
    pub fn beats(start: u32, end: u32, on: bool) -> Self {
        let tpb = u64::from(TICKS_PER_BEAT);
        LoopRange { start: u64::from(start) * tpb, end: u64::from(end) * tpb, on }
    }

    /// No range has been set.
    pub fn is_unset(&self) -> bool {
        self.end <= self.start && !self.on
    }

    /// The range when it is set and on, as start and end ticks.
    pub fn active_ticks(&self) -> Option<(Tick, Tick)> {
        (self.on && self.end > self.start).then_some((self.start, self.end))
    }
}

impl Project {
    /// An empty project: 120 BPM, 8 pads with no sound yet, a 4-beat loop of 16 steps, snap on at 1/16.
    pub fn new(name: &str) -> Project {
        let mut p = Project {
            version: PROJECT_VERSION,
            name: name.to_string(),
            tempo: Tempo::default(),
            keys: Vec::new(),
            instruments: Vec::new(),
            loop_: Loop::of_beats(4, 4),
            passes: Vec::new(),
            timeline: Timeline::default(),
            quantize: Quantize::default(),
            bank: Vec::new(),
            arrangement: crate::bank::Arrangement::default(),
            backing: None,
            arrangement_loop: LoopRange::default(),
            timeline_loop: LoopRange::default(),
        };
        p.set_pad_count(8).expect("8 pads is within the limit");
        p
    }

    pub fn key(&self, id: KeyId) -> Option<&PatternKey> {
        self.keys.iter().find(|k| k.id == id)
    }

    pub fn key_mut(&mut self, id: KeyId) -> Option<&mut PatternKey> {
        self.keys.iter_mut().find(|k| k.id == id)
    }

    pub fn instrument(&self, id: InstrumentId) -> Option<&Instrument> {
        self.instruments.iter().find(|i| i.id == id)
    }

    pub fn pass(&self, id: PassId) -> Option<&Pass> {
        self.passes.iter().find(|p| p.id == id)
    }

    /// Sets the number of pads. New pads are labelled with their number; removed pads take their hits (in the loop and in passes) with
    /// them. The number of steps is not touched.
    pub fn set_pad_count(&mut self, count: usize) -> Result<(), CoreError> {
        if count > MAX_KEYS {
            return Err(invalid(format!("a project has at most {MAX_KEYS} pads, not {count}")));
        }
        if self.keys.len() > count {
            let gone: BTreeSet<KeyId> = self.keys.drain(count..).map(|k| k.id).collect();
            self.loop_.hits.retain(|h| !gone.contains(&h.key));
            for pass in &mut self.passes {
                pass.hits.retain(|h| !gone.contains(&h.key));
            }
        }
        let mut next = self.keys.iter().map(|k| k.id.0 + 1).max().unwrap_or(0);
        while self.keys.len() < count {
            self.keys.push(PatternKey {
                id: KeyId(next),
                label: (self.keys.len() + 1).to_string(),
                instrument: None,
                chain: Vec::new(),
                hotkey: None,
                trigger: Trigger::OneShot,
            });
            next += 1;
        }
        Ok(())
    }

    /// Sets the loop's length in beats and the steps per beat. Hits are stored in ticks, so they stay where they are; hits at or past
    /// a shorter loop's end are dropped.
    pub fn set_loop_shape(&mut self, beats: u16, subdivision: u8) -> Result<(), CoreError> {
        Loop::check_shape(beats, subdivision)?;
        self.loop_.length = u64::from(beats) * u64::from(TICKS_PER_BEAT);
        self.loop_.subdivision = subdivision;
        let end = self.loop_.ticks();
        self.loop_.hits.retain(|h| h.at < end);
        Ok(())
    }

    /// Sets the loop's length to `bars` bars. A longer loop repeats the pattern into the new bars; a shorter one cuts the steps past
    /// its end. Recorded passes are left as they were played.
    pub fn set_loop_bars(&mut self, bars: u16) -> Result<(), CoreError> {
        if bars == 0 || bars > Loop::MAX_BARS {
            return Err(invalid(format!("a loop has 1 to {} bars, not {bars}", Loop::MAX_BARS)));
        }
        let beats = bars * BEATS_PER_BAR;
        Loop::check_shape(beats, self.loop_.subdivision)?;
        let (from, to) = (self.loop_.ticks(), u64::from(beats) * u64::from(TICKS_PER_BEAT));
        // new bars copy the last bar (what was played most recently is what continues)
        self.loop_.hits = extend_last_bar(&self.loop_.hits, from, to, BAR_TICKS);
        self.loop_.length = to;
        Ok(())
    }

    /// Sets the step resolution: the loop's steps per beat follow `grid` (1/8 is 8 steps a bar, 1/32 is 32), and so does the snap
    /// grid for recorded presses. A finer grid keeps every step where it is. A coarser one moves each loop step that is off the new
    /// grid to its nearest step (a tie goes to the later one, the loop end wraps to the start), and two steps of one pad that land
    /// together become one. Recorded passes keep their exact ticks: they are what was played.
    pub fn set_resolution(&mut self, grid: Grid) -> Result<Resnapped, CoreError> {
        let per_beat = grid.steps_per_beat();
        Loop::check_length(self.loop_.length, per_beat)?;
        self.loop_.subdivision = per_beat;
        self.quantize.grid = grid;
        let (step, end) = (grid.ticks(), self.loop_.ticks());
        let mut r = Resnapped::default();
        let mut seen = BTreeSet::new();
        let mut kept = Vec::with_capacity(self.loop_.hits.len());
        for mut h in std::mem::take(&mut self.loop_.hits) {
            let mut at = (h.at + step / 2) / step * step;
            if at >= end {
                at = 0;
            }
            if at != h.at {
                r.moved += 1;
                h.at = at;
                h.raw_at = None;
            }
            if seen.insert((h.key, at)) {
                kept.push(h);
            } else {
                r.merged += 1;
            }
        }
        kept.sort_by_key(|h| (h.at, h.key));
        self.loop_.hits = kept;
        Ok(r)
    }

    /// Adds an empty pad at the end and returns its key. An empty `label` names it by its number. Key ids are never taken from a pad
    /// that is still here.
    pub fn add_pad(&mut self, label: &str) -> Result<KeyId, CoreError> {
        if self.keys.len() >= MAX_KEYS {
            return Err(invalid(format!("a project has at most {MAX_KEYS} pads")));
        }
        let id = KeyId(self.keys.iter().map(|k| k.id.0 + 1).max().unwrap_or(0));
        let label = if label.trim().is_empty() { (self.keys.len() + 1).to_string() } else { label.trim().to_string() };
        self.keys.push(PatternKey { id, label, instrument: None, chain: Vec::new(), hotkey: None, trigger: Trigger::OneShot });
        Ok(id)
    }

    /// Removes the pad `key`, with its steps in the loop and its hits in recorded passes. Its sound leaves the project when no other
    /// pad uses it. The last pad may go, leaving an empty kit.
    pub fn remove_pad(&mut self, key: KeyId) -> Result<RemovedPad, CoreError> {
        let Some(i) = self.keys.iter().position(|k| k.id == key) else {
            return Err(invalid(format!("there is no key {}", key.0)));
        };
        let gone = self.keys.remove(i);
        let mut r = RemovedPad::default();
        let before = self.loop_.hits.len();
        self.loop_.hits.retain(|h| h.key != key);
        r.loop_hits = before - self.loop_.hits.len();
        for p in &mut self.passes {
            let before = p.hits.len();
            p.hits.retain(|h| h.key != key);
            if p.hits.len() < before {
                r.pass_hits += before - p.hits.len();
                r.passes += 1;
            }
        }
        r.saved_hits = self.bank_forget_key(key);
        if let Some(inst) = gone.instrument
            && !self.keys.iter().any(|k| k.instrument == Some(inst))
        {
            self.instruments.retain(|x| x.id != inst);
            r.sound_dropped = true;
        }
        Ok(r)
    }

    pub fn set_tempo(&mut self, bpm: f64) -> Result<(), CoreError> {
        self.tempo = Tempo::new(bpm)?;
        Ok(())
    }

    /// Whether `key` has a hit on loop step `step` (counted from zero).
    pub fn step_is_on(&self, key: KeyId, step: u32) -> bool {
        let at = u64::from(step) * self.loop_.ticks_per_step();
        self.loop_.hits.iter().any(|h| h.key == key && h.at == at)
    }

    /// Switches a step on or off and returns whether it is now on.
    pub fn toggle_step(&mut self, key: KeyId, step: u32) -> Result<bool, CoreError> {
        if self.key(key).is_none() {
            return Err(invalid(format!("there is no key {}", key.0)));
        }
        if step >= self.loop_.steps() {
            return Err(invalid(format!("step {step} is outside a loop of {} steps", self.loop_.steps())));
        }
        let at = u64::from(step) * self.loop_.ticks_per_step();
        let before = self.loop_.hits.len();
        self.loop_.hits.retain(|h| !(h.key == key && h.at == at));
        if self.loop_.hits.len() == before {
            self.loop_.hits.push(Hit::new(key, at));
            self.loop_.hits.sort_by_key(|h| (h.at, h.key));
            return Ok(true);
        }
        Ok(false)
    }

    /// Switches a cell of recorded pass `pass` on or off and returns whether it is now on. A cell is one step of the loop's grid
    /// over the pass's own length: off removes every hit of the key inside it (recorded ones too, off-grid or not), on adds one at
    /// the cell's start. The loop's own hits are not touched.
    pub fn toggle_pass_step(&mut self, pass: PassId, key: KeyId, step: u32) -> Result<bool, CoreError> {
        if self.key(key).is_none() {
            return Err(invalid(format!("there is no key {}", key.0)));
        }
        let per = self.loop_.ticks_per_step().max(1);
        let Some(p) = self.passes.iter_mut().find(|p| p.id == pass) else {
            return Err(invalid(format!("there is no pass {}", pass.0)));
        };
        if u64::from(step) * per >= p.ticks() {
            return Err(invalid(format!("step {step} is outside a pass of {}", length_text(p.length))));
        }
        let (from, to) = (u64::from(step) * per, (u64::from(step) + 1) * per);
        let before = p.hits.len();
        p.hits.retain(|h| !(h.key == key && h.at >= from && h.at < to));
        if p.hits.len() == before {
            p.hits.push(Hit::new(key, from));
            p.hits.sort_by_key(|h| (h.at, h.key));
            return Ok(true);
        }
        Ok(false)
    }

    /// Adds an instrument and returns its id.
    pub fn add_instrument(&mut self, name: &str, source: ContentRef) -> InstrumentId {
        let id = InstrumentId(self.instruments.iter().map(|i| i.id.0 + 1).max().unwrap_or(0));
        self.instruments.push(Instrument { id, name: name.to_string(), source, origin: None, chain: Vec::new(), follow_tempo: None });
        id
    }

    /// Puts a new pass (a copy of `hits`) at the end of the timeline and returns its id.
    /// `length` is the pass's loop length in ticks.
    pub fn append_pass(&mut self, hits: Vec<Hit>, length: Tick) -> PassId {
        let id = PassId(self.passes.iter().map(|p| p.id.0 + 1).max().unwrap_or(0));
        let start = self.timeline.passes.iter().filter_map(|pl| self.pass(pl.pass).map(|p| pl.start + p.ticks())).max().unwrap_or(0);
        self.passes.push(Pass { id, hits, length, muted: false });
        self.timeline.passes.push(Placed { pass: id, start });
        id
    }

    /// Removes a pass and its place on the timeline; the passes after it move up to close the gap. Returns whether it existed.
    pub fn delete_pass(&mut self, id: PassId) -> bool {
        let Some(pass) = self.pass(id) else { return false };
        let ticks = pass.ticks();
        let start = self.timeline.passes.iter().find(|pl| pl.pass == id).map(|pl| pl.start);
        self.passes.retain(|p| p.id != id);
        self.timeline.passes.retain(|pl| pl.pass != id);
        if let Some(start) = start {
            for pl in &mut self.timeline.passes {
                if pl.start > start {
                    pl.start -= ticks;
                }
            }
        }
        true
    }

    /// Removes the pass that was placed last (undo of a recording). Returns its id.
    pub fn undo_last_pass(&mut self) -> Option<PassId> {
        let id = self.timeline.passes.iter().max_by_key(|pl| pl.start)?.pass;
        self.delete_pass(id);
        Some(id)
    }

    /// The pass that plays last on the timeline.
    pub fn last_pass(&self) -> Option<&Pass> {
        let id = self.timeline.passes.iter().max_by_key(|pl| pl.start)?.pass;
        self.pass(id)
    }

    /// Mutes or unmutes a pass. A muted pass keeps its place and is silent. Returns whether it existed.
    pub fn set_pass_muted(&mut self, id: PassId, muted: bool) -> bool {
        self.passes.iter_mut().find(|p| p.id == id).map(|p| p.muted = muted).is_some()
    }

    /// Makes the snap of every hit in a pass permanent: the raw ticks are dropped and can no longer be re-quantised.
    pub fn commit_pass(&mut self, id: PassId) -> bool {
        let Some(p) = self.passes.iter_mut().find(|p| p.id == id) else { return false };
        p.hits.iter_mut().for_each(|h| h.raw_at = None);
        true
    }

    /// Re-snaps a pass's uncommitted hits from their raw ticks under the project's quantize setting. Returns how many moved.
    pub fn requantize_pass(&mut self, id: PassId) -> Option<usize> {
        let q = self.quantize;
        let p = self.passes.iter_mut().find(|p| p.id == id)?;
        let ticks = p.ticks();
        Some(crate::record::requantize(&mut p.hits, &q, ticks))
    }

    /// Checks every rule of the model: ids are unique, references exist, hits are inside their loop, values are in range.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.version == 0 || self.version > PROJECT_VERSION {
            return Err(CoreError::TooNew { found: self.version, supported: PROJECT_VERSION });
        }
        self.tempo.check()?;
        if let Some(b) = &self.backing {
            b.validate()?;
        }
        if !self.quantize.is_valid() {
            return Err(invalid("the quantize strength must be between 0 and 1"));
        }
        Loop::check_length(self.loop_.length, self.loop_.subdivision)?;
        if self.keys.len() > MAX_KEYS {
            return Err(invalid(format!("a project has at most {MAX_KEYS} pads, not {}", self.keys.len())));
        }
        unique("key", self.keys.iter().map(|k| k.id.0))?;
        unique("instrument", self.instruments.iter().map(|i| i.id.0))?;
        unique("pass", self.passes.iter().map(|p| p.id.0))?;
        for k in &self.keys {
            if let Some(i) = k.instrument
                && self.instrument(i).is_none()
            {
                return Err(invalid(format!("key {} uses instrument {} which does not exist", k.id.0, i.0)));
            }
        }
        for i in &self.instruments {
            if let Some(f) = i.follow_tempo
                && (!f.reference_bpm.is_finite() || f.reference_bpm < Tempo::MIN_BPM || f.reference_bpm > Tempo::MAX_BPM)
            {
                return Err(invalid(format!("instrument {} has a follow-tempo reference outside the tempo range", i.id.0)));
            }
        }
        self.check_hits("the loop", &self.loop_.hits, self.loop_.ticks())?;
        for p in &self.passes {
            if p.length == 0 || p.length > MAX_LOOP_TICKS {
                return Err(invalid(format!("pass {} is {} long", p.id.0, length_text(p.length))));
            }
            self.check_hits(&format!("pass {}", p.id.0), &p.hits, p.ticks())?;
        }
        for placed in &self.timeline.passes {
            if self.pass(placed.pass).is_none() {
                return Err(invalid(format!("the timeline places pass {} which does not exist", placed.pass.0)));
            }
        }
        self.check_bank()?;
        Ok(())
    }

    fn check_hits(&self, place: &str, hits: &[Hit], end: Tick) -> Result<(), CoreError> {
        for h in hits {
            if self.key(h.key).is_none() {
                return Err(invalid(format!("{place} has a hit on key {} which does not exist", h.key.0)));
            }
            if h.at >= end {
                return Err(invalid(format!("{place} has a hit at tick {} past its end at {end}", h.at)));
            }
            if h.length == Some(0) {
                return Err(invalid(format!("{place} has a hit with zero length")));
            }
        }
        Ok(())
    }
}

fn unique(what: &str, ids: impl Iterator<Item = u32>) -> Result<(), CoreError> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(invalid(format!("two {what}s have the id {id}")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> Project {
        let mut p = Project::new("t");
        let inst = p.add_instrument("kick", ContentRef::of(b"kick"));
        p.keys[0].instrument = Some(inst);
        p
    }

    #[test]
    fn a_new_project_has_the_defaults() {
        let p = Project::new("Beat");
        assert_eq!((p.keys.len(), p.loop_.steps(), p.tempo.bpm), (8, 16, 120.0));
        assert_eq!(p.keys[7].label, "8");
        assert!(p.quantize.enabled);
        p.validate().unwrap();
    }

    #[test]
    fn pads_and_steps_are_independent_and_configurable() {
        let mut p = project();
        p.set_pad_count(32).unwrap();
        p.set_loop_shape(8, 3).unwrap();
        assert_eq!((p.keys.len(), p.loop_.steps()), (32, 24));
        p.validate().unwrap();
        assert!(p.set_pad_count(0).is_ok() && p.set_pad_count(MAX_KEYS + 1).is_err());
        assert!(p.set_loop_shape(0, 4).is_err() && p.set_loop_shape(4, 0).is_err() && p.set_loop_shape(4, 7).is_err());
        assert_eq!(p.loop_.steps(), 24, "a refused change leaves the loop alone");
    }

    #[test]
    fn removing_pads_removes_their_hits_everywhere() {
        let mut p = project();
        let last = p.keys[7].id;
        p.toggle_step(last, 3).unwrap();
        p.toggle_step(p.keys[0].id, 0).unwrap();
        p.append_pass(vec![Hit::new(last, 10), Hit::new(p.keys[0].id, 20)], 4 * 960);
        p.set_pad_count(4).unwrap();
        assert_eq!(p.loop_.hits.len(), 1);
        assert_eq!(p.passes[0].hits.len(), 1);
        p.validate().unwrap();
        p.set_pad_count(6).unwrap();
        assert_eq!(p.keys.iter().map(|k| k.id.0).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5], "new keys continue after the highest remaining id");
    }

    #[test]
    fn shortening_the_loop_drops_hits_past_the_end_and_changing_steps_moves_nothing() {
        let mut p = project();
        let k = p.keys[0].id;
        p.toggle_step(k, 0).unwrap();
        p.toggle_step(k, 12).unwrap(); // tick 2880, in beat 4
        p.set_loop_shape(4, 8).unwrap();
        assert_eq!(p.loop_.hits.iter().map(|h| h.at).collect::<Vec<_>>(), vec![0, 2880]);
        p.set_loop_shape(2, 4).unwrap();
        assert_eq!(p.loop_.hits.iter().map(|h| h.at).collect::<Vec<_>>(), vec![0]);
    }

    #[test]
    fn toggling_a_step_adds_and_removes_one_hit_on_the_step_tick() {
        let mut p = project();
        let k = p.keys[0].id;
        assert!(p.toggle_step(k, 5).unwrap());
        assert!(p.step_is_on(k, 5));
        assert_eq!(p.loop_.hits[0].at, 5 * 240);
        assert!(!p.toggle_step(k, 5).unwrap());
        assert!(p.loop_.hits.is_empty());
        assert!(p.toggle_step(k, 16).is_err());
        assert!(p.toggle_step(KeyId(99), 0).is_err());
    }

    #[test]
    fn append_pass_places_it_after_the_last_one() {
        let mut p = project();
        let a = p.append_pass(vec![], 4 * 960);
        let b = p.append_pass(vec![], 2 * 960);
        let c = p.append_pass(vec![], 4 * 960);
        let starts: Vec<(PassId, Tick)> = p.timeline.passes.iter().map(|x| (x.pass, x.start)).collect();
        assert_eq!(starts, vec![(a, 0), (b, 3840), (c, 3840 + 1920)]);
    }

    #[test]
    fn validation_names_the_broken_rule() {
        let mut p = project();
        p.loop_.hits.push(Hit::new(KeyId(0), 3840));
        assert!(p.validate().unwrap_err().to_string().contains("past its end"));
        p.loop_.hits.clear();
        p.keys[1].id = KeyId(0);
        assert!(p.validate().unwrap_err().to_string().contains("two keys"));
        let mut p = project();
        p.keys[0].instrument = Some(InstrumentId(9));
        assert!(p.validate().unwrap_err().to_string().contains("does not exist"));
        let mut p = project();
        p.loop_.hits.push(Hit::new(KeyId(77), 0));
        assert!(p.validate().is_err());
        let mut p = project();
        p.timeline.passes.push(Placed { pass: PassId(3), start: 0 });
        assert!(p.validate().is_err());
        let mut p = project();
        p.tempo.bpm = 5.0;
        assert!(p.validate().is_err());
        let mut p = project();
        p.version = 99;
        assert!(matches!(p.validate(), Err(CoreError::TooNew { found: 99, .. })));
        let mut p = project();
        p.loop_.hits.push(Hit { key: KeyId(0), at: 0, raw_at: None, length: Some(0) });
        assert!(p.validate().is_err());
    }

    #[test]
    fn the_step_resolution_sets_the_steps_per_bar_and_the_snap_grid() {
        let mut p = project();
        assert_eq!((p.loop_.resolution(), p.loop_.steps_per_bar(), p.loop_.steps()), (Some(Grid::Sixteenth), 16, 16));
        for (grid, per_bar) in [
            (Grid::Quarter, 4),
            (Grid::Eighth, 8),
            (Grid::ThirtySecond, 32),
            (Grid::SixtyFourth, 64),
            (Grid::EighthTriplet, 12),
            (Grid::SixteenthTriplet, 24),
        ] {
            p.set_resolution(grid).unwrap();
            assert_eq!((p.loop_.resolution(), p.loop_.steps_per_bar(), p.quantize.grid), (Some(grid), per_bar, grid));
            assert_eq!(p.loop_.steps(), per_bar * u32::from(p.loop_.beats()) / u32::from(BEATS_PER_BAR));
            p.validate().unwrap();
        }
        p.set_loop_shape(8, 8).unwrap();
        assert_eq!((p.loop_.steps(), p.loop_.steps_per_bar()), (64, 32));
    }

    #[test]
    fn a_finer_resolution_keeps_every_step_and_a_coarser_one_moves_them_to_its_grid() {
        let mut p = project();
        p.toggle_step(KeyId(0), 1).unwrap(); // tick 240
        p.toggle_step(KeyId(0), 15).unwrap(); // tick 3600
        p.toggle_step(KeyId(1), 0).unwrap();
        assert_eq!(p.set_resolution(Grid::ThirtySecond).unwrap(), Resnapped::default());
        assert!(p.step_is_on(KeyId(0), 2) && p.step_is_on(KeyId(0), 30) && p.step_is_on(KeyId(1), 0));
        p.toggle_step(KeyId(1), 1).unwrap(); // tick 120: only on the 1/32 grid
        // to 1/8 (480 ticks a step): 240 ties and goes up to 480, 3600 rounds to 3840 which is the end and wraps to 0, and 120 rounds
        // down to 0 where pad 1 already has a step, so the two become one.
        let r = p.set_resolution(Grid::Eighth).unwrap();
        assert_eq!(r, Resnapped { moved: 3, merged: 1 });
        assert!(p.step_is_on(KeyId(0), 1) && p.step_is_on(KeyId(0), 0) && p.step_is_on(KeyId(1), 0));
        assert_eq!(p.loop_.hits.len(), 3);
        // to 1/4: pad 0's 480 ties and goes up to 960, where it already has a step.
        p.toggle_step(KeyId(0), 2).unwrap(); // tick 960
        let r = p.set_resolution(Grid::Quarter).unwrap();
        assert_eq!(r, Resnapped { moved: 1, merged: 1 });
        assert_eq!(p.loop_.hits.iter().filter(|h| h.key == KeyId(0)).count(), 2);
        p.validate().unwrap();
        // triplets: 1/8T steps are 320 ticks.
        p.set_resolution(Grid::EighthTriplet).unwrap();
        assert_eq!(p.loop_.ticks_per_step(), 320);
        assert!(p.step_is_on(KeyId(0), 3));
    }

    #[test]
    fn recorded_passes_keep_their_ticks_when_the_resolution_changes() {
        let mut p = project();
        p.append_pass(vec![Hit { key: KeyId(0), at: 130, raw_at: Some(127), length: None }], 4 * 960);
        p.set_resolution(Grid::Quarter).unwrap();
        assert_eq!(p.passes[0].hits[0].at, 130);
    }

    #[test]
    fn pads_are_added_empty_and_removed_with_their_steps_and_hits() {
        let mut p = project();
        let n = p.keys.len();
        let id = p.add_pad("").unwrap();
        assert_eq!((p.keys.len(), id, p.keys[n].label.as_str(), p.keys[n].instrument), (n + 1, KeyId(n as u32), "9", None));
        assert_eq!(p.add_pad(" Clap ").unwrap(), KeyId(n as u32 + 1));
        assert_eq!(p.keys.last().unwrap().label, "Clap");
        p.toggle_step(KeyId(0), 0).unwrap();
        p.toggle_step(KeyId(0), 4).unwrap();
        p.toggle_step(KeyId(1), 4).unwrap();
        p.append_pass(vec![Hit::new(KeyId(0), 10), Hit::new(KeyId(1), 20)], 4 * 960);
        p.append_pass(vec![Hit::new(KeyId(0), 30)], 4 * 960);
        p.append_pass(vec![Hit::new(KeyId(2), 30)], 4 * 960);
        let r = p.remove_pad(KeyId(0)).unwrap();
        assert_eq!(r, RemovedPad { loop_hits: 2, pass_hits: 2, passes: 2, saved_hits: 0, sound_dropped: true });
        assert!(p.instruments.is_empty() && p.key(KeyId(0)).is_none());
        assert_eq!((p.passes.len(), p.passes[1].hits.len()), (3, 0)); // an emptied pass stays where it was
        p.validate().unwrap();
        // a sound shared with another pad stays.
        let kick = p.add_instrument("kick", ContentRef::of(b"kick"));
        p.keys[0].instrument = Some(kick);
        p.keys[1].instrument = Some(kick);
        let first = p.keys[0].id;
        assert!(!p.remove_pad(first).unwrap().sound_dropped);
        assert!(p.instrument(kick).is_some());
        assert!(p.remove_pad(KeyId(0)).is_err(), "a missing id is still refused");
        while !p.keys.is_empty() {
            p.remove_pad(p.keys[0].id).unwrap();
        }
        assert!(p.keys.is_empty());
        p.validate().unwrap();
        while p.keys.len() < MAX_KEYS {
            p.add_pad("").unwrap();
        }
        assert!(p.add_pad("").is_err());
        p.validate().unwrap();
    }

    #[test]
    fn the_default_trigger_is_one_shot_and_chain_steps_build_fluently() {
        let p = project();
        assert_eq!(p.keys[0].trigger, Trigger::OneShot);
        let step = ChainStep::new("weirdnet.gain").float("gain_db", -6.0).flag("invert", true);
        assert_eq!(step.params.len(), 2);
        assert_eq!(step.params["gain_db"], Param::Float(-6.0));
    }
}
