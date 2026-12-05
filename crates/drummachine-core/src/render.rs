//! A project to audio, with the engine's offline mixer: the same mixer a device callback uses, so an export is what you hear.
//!
//! Each key's sound is its instrument's audio through the instrument's chain and then the key's chain, converted to the render
//! format. Hits become scene events on exact frames (one tick-to-frame conversion each, so nothing drifts), and the scene is mixed.

use crate::backing::Prepared;
use crate::content::ContentStore;
use crate::error::{CoreError, invalid};
use crate::model::{ChainStep, Hit, Instrument, KeyId, Param, PassId, PatternKey, Project, StretchQuality, Trigger};
use crate::time::{Tempo, Tick};
use std::collections::BTreeMap;
use std::sync::Arc;
use weirdnet_audio_engine::{Scene, SceneEvent, render_offline, render_to_end};
use weirdnet_audio_plugin::{ParamValues, PluginInstance, Registry, apply_chain};
use weirdnet_media::pcm::Pcm;
use weirdnet_media::waveform::{WavFormat, Waveform};

/// The format to render in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSpec {
    pub sample_rate: u32,
    /// 1 or 2.
    pub channels: u16,
    /// How long a gated sound takes to fade out after its key is released, in milliseconds.
    pub release_ms: u32,
}

impl RenderSpec {
    pub const fn new(sample_rate: u32, channels: u16) -> RenderSpec {
        RenderSpec { sample_rate, channels, release_ms: 5 }
    }

    fn release_frames(&self) -> u32 {
        (u64::from(self.sample_rate) * u64::from(self.release_ms) / 1000) as u32
    }
}

impl Default for RenderSpec {
    fn default() -> Self {
        RenderSpec::new(48_000, 2)
    }
}

/// What to render.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// The step loop, `repeats` times.
    Loop { repeats: u32 },
    /// One recorded pass.
    Pass(PassId),
    /// Every pass in its place on the timeline (muted passes are silent but keep their time).
    Timeline,
    /// The saved loops lined up on the arrangement (R2b).
    Arrangement,
    /// One key's processed sound, as it plays: the per-column export.
    Key(KeyId),
}

/// What happens to sounds still ringing when the rendered span ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tail {
    /// The render ends with the span; a ringing sound is cut.
    Cut,
    /// The render runs on until the last sound ends, so it is longer than the span.
    Keep,
    /// The render is the span's length, and the tail is mixed onto its start, so it loops without a gap.
    Wrap,
}

fn instance(step: &ChainStep) -> PluginInstance {
    let mut values = ParamValues::new();
    for (name, value) in &step.params {
        values = match value {
            Param::Float(x) => values.with_float(name, *x),
            Param::Bool(b) => values.with_bool(name, *b),
            Param::Choice(c) => values.with_choice(name, c),
        };
    }
    PluginInstance { plugin: step.plugin.clone(), values, bypass: step.bypass }
}

/// The sound a key plays: its instrument's audio in the render format, through the instrument's chain and then the key's.
/// `None` when the key has no instrument.
pub fn key_sound(
    project: &Project,
    key: KeyId,
    store: &dyn ContentStore,
    registry: &Registry,
    spec: &RenderSpec,
) -> Result<Option<Waveform>, CoreError> {
    let Some((inst, key)) = sound_parts(project, key)? else { return Ok(None) };
    let wave = decode(inst, store, spec)?;
    Ok(Some(apply_chain(registry, &wave, &full_chain(project, inst, key))?))
}

/// A key's instrument and the key, or `None` when the key has no instrument.
pub(crate) fn sound_parts(project: &Project, key: KeyId) -> Result<Option<(&Instrument, &PatternKey)>, CoreError> {
    let key = project.key(key).ok_or_else(|| invalid(format!("there is no key {}", key.0)))?;
    let Some(inst_id) = key.instrument else { return Ok(None) };
    let inst = project.instrument(inst_id).ok_or_else(|| invalid(format!("key {} uses a missing instrument", key.id.0)))?;
    Ok(Some((inst, key)))
}

/// The instrument's audio from the store, in the render format.
pub(crate) fn decode(inst: &Instrument, store: &dyn ContentStore, spec: &RenderSpec) -> Result<Waveform, CoreError> {
    convert(Waveform::from_wav(&store.get(&inst.source)?)?, spec)
}

/// How many times as long a follow-tempo instrument's sound is at the project's tempo: `reference_bpm / bpm`, kept inside the duration
/// plugin's range and rounded to a step of half a percent (so a drag of the tempo makes few distinct sounds, and live and export agree).
/// `None` for an instrument that does not follow the tempo, or when the ratio is 1.
pub fn follow_ratio(project: &Project, inst: &Instrument) -> Option<f64> {
    let f = inst.follow_tempo?;
    let ratio = ((f.reference_bpm / project.tempo.bpm).clamp(0.25, 4.0) * 200.0).round() / 200.0;
    (ratio != 1.0).then_some(ratio)
}

fn follow_step(project: &Project, inst: &Instrument) -> Option<ChainStep> {
    let ratio = follow_ratio(project, inst)?;
    let quality = match inst.follow_tempo?.quality {
        StretchQuality::Fast => "fast",
        StretchQuality::Good | StretchQuality::Best => "good",
    };
    Some(ChainStep::new("weirdnet.duration").choice("mode", "stretch").float("ratio", ratio).choice("quality", quality))
}

/// The instrument's chain and then the key's, without any follow-tempo stretch.
pub(crate) fn plain_chain(inst: &Instrument, key: &PatternKey) -> Vec<PluginInstance> {
    inst.chain.iter().chain(key.chain.iter()).map(instance).collect()
}

/// The instrument's chain, the follow-tempo stretch if there is one, then the key's chain: the order of the plan.
pub(crate) fn full_chain(project: &Project, inst: &Instrument, key: &PatternKey) -> Vec<PluginInstance> {
    let mut steps: Vec<ChainStep> = inst.chain.clone();
    steps.extend(follow_step(project, inst));
    steps.extend(key.chain.iter().cloned());
    steps.iter().map(instance).collect()
}

pub(crate) fn convert(wave: Waveform, spec: &RenderSpec) -> Result<Waveform, CoreError> {
    if spec.channels == 0 || spec.channels > 2 || spec.sample_rate == 0 {
        return Err(invalid("a render is mono or stereo at a sample rate above zero"));
    }
    let wave = if wave.sample_rate() == spec.sample_rate {
        wave
    } else {
        // Sounds at another rate go through the media crate's windowed-sinc resampler, which works in 16 bits.
        Waveform::from_pcm(&wave.to_pcm().resample(spec.sample_rate))?
    };
    if spec.channels == 1 { Ok(wave.to_mono()) } else { Ok(wave.to_stereo()?) }
}

struct Placement {
    hits: Vec<(Tick, Hit)>,
    span_ticks: Tick,
}

fn placement(project: &Project, target: &Target) -> Result<Placement, CoreError> {
    match target {
        Target::Loop { repeats } => {
            let len = project.loop_.ticks();
            let hits = (0..u64::from(*repeats)).flat_map(|r| project.loop_.hits.iter().map(move |h| (r * len, *h))).collect();
            Ok(Placement { hits, span_ticks: len * u64::from(*repeats) })
        }
        Target::Pass(id) => {
            let pass = project.pass(*id).ok_or_else(|| invalid(format!("there is no pass {}", id.0)))?;
            Ok(Placement { hits: pass.hits.iter().map(|h| (0, *h)).collect(), span_ticks: pass.ticks() })
        }
        Target::Timeline => {
            let mut hits = Vec::new();
            let mut span = 0;
            for placed in &project.timeline.passes {
                let pass = project.pass(placed.pass).ok_or_else(|| invalid(format!("there is no pass {}", placed.pass.0)))?;
                span = span.max(placed.start + pass.ticks());
                if !pass.muted {
                    hits.extend(pass.hits.iter().map(|h| (placed.start, *h)));
                }
            }
            Ok(Placement { hits, span_ticks: span })
        }
        Target::Arrangement => {
            let (hits, beats) = project.arrangement_hits();
            Ok(Placement { hits: hits.into_iter().map(|h| (0, h)).collect(), span_ticks: u64::from(beats) * u64::from(crate::time::TICKS_PER_BEAT) })
        }
        Target::Key(_) => Err(invalid("a key has no hits to place")),
    }
}

/// Renders `target` in the format `spec`. Keys with no instrument are silent. `registry` supplies the plugins the chains name.
pub fn render(
    project: &Project,
    store: &dyn ContentStore,
    registry: &Registry,
    spec: &RenderSpec,
    target: &Target,
    tail: Tail,
) -> Result<Waveform, CoreError> {
    project.validate()?;
    if let Target::Key(key) = target {
        return key_sound(project, *key, store, registry, spec)?.ok_or_else(|| invalid(format!("key {} has no instrument", key.0)));
    }
    let placement = placement(project, target)?;
    let rate = spec.sample_rate;
    let tempo: Tempo = project.tempo;

    let (sounds, sound_of) = key_sounds(project, store, registry, spec)?;

    let mut sounds = sounds;
    let mut events = hit_events(project, &placement.hits, &sound_of, rate);
    let mut span = tempo.tick_to_frame(placement.span_ticks, rate) as usize;
    // the backing track, when the project has one and asks for it to be exported (the arrangement and the song only)
    if let Some(b) = project.backing.as_ref().filter(|b| b.export && b.sounds() && matches!(target, Target::Arrangement | Target::Timeline)) {
        let prepared = Prepared::load(b, store, spec)?;
        let offset = b.offset_frames(rate);
        let skip = (-offset).max(0) as usize;
        if skip < prepared.whole().frames() {
            events.push(SceneEvent::new(offset.max(0) as u64, sounds.len() as u32).with_gain(b.gain));
            sounds.push(prepared.whole().slice_frames(skip, prepared.whole().frames()));
            span = span.max(prepared.end_frame(b) as usize);
        }
    }

    let scene = Arc::new(Scene::new(rate, spec.channels, sounds, events, spec.release_frames())?);
    Ok(match tail {
        Tail::Cut => render_offline(&scene, span),
        Tail::Keep => render_offline(&scene, span.max(scene.end_frame() as usize)),
        Tail::Wrap => wrap(&render_to_end(&scene), span),
    })
}

/// Folds everything past `span` frames back onto the start and keeps `span` frames.
fn wrap(full: &Waveform, span: usize) -> Waveform {
    let ch = usize::from(full.channels());
    let mut out = vec![0.0f32; span * ch];
    if span > 0 {
        for (i, s) in full.samples().iter().enumerate() {
            out[i % (span * ch)] += s;
        }
    }
    Waveform::new(full.sample_rate(), full.channels(), out).expect("whole frames")
}

/// A waveform as WAV bytes in `format`: 16-bit, 24-bit or 32-bit float.
pub fn to_wav(wave: &Waveform, format: WavFormat) -> Vec<u8> {
    wave.to_wav(format)
}

/// Converts a waveform to the 16-bit PCM type of `weirdnet-media`, for code that works in it.
pub fn to_pcm(wave: &Waveform) -> Pcm {
    wave.to_pcm()
}

/// Every key's sound (keys with no instrument have none) and which scene sound belongs to which key.
pub fn key_sounds(
    project: &Project,
    store: &dyn ContentStore,
    registry: &Registry,
    spec: &RenderSpec,
) -> Result<(Vec<Waveform>, BTreeMap<KeyId, u32>), CoreError> {
    key_sounds_with(project, &mut |key| key_sound(project, key, store, registry, spec))
}

/// Like [`key_sounds`], with `supply` giving each key's sound (the live side supplies cached or stand-in sounds).
pub fn key_sounds_with(
    project: &Project,
    supply: &mut dyn FnMut(KeyId) -> Result<Option<Waveform>, CoreError>,
) -> Result<(Vec<Waveform>, BTreeMap<KeyId, u32>), CoreError> {
    let mut sound_of = BTreeMap::new();
    let mut sounds = Vec::new();
    for key in &project.keys {
        if let Some(w) = supply(key.id)? {
            sound_of.insert(key.id, sounds.len() as u32);
            sounds.push(w);
        }
    }
    Ok((sounds, sound_of))
}

/// Scene events for hits placed at `(offset ticks, hit)`: one tick-to-frame conversion each, so nothing drifts.
fn hit_events(project: &Project, hits: &[(Tick, Hit)], sound_of: &BTreeMap<KeyId, u32>, rate: u32) -> Vec<SceneEvent> {
    hit_events_shifted(project, hits, sound_of, rate, 0)
}

/// Like [`hit_events`], each event `shift` frames later (earlier when negative); events that would start before frame 0 are left out.
fn hit_events_shifted(project: &Project, hits: &[(Tick, Hit)], sound_of: &BTreeMap<KeyId, u32>, rate: u32, shift: i64) -> Vec<SceneEvent> {
    let tempo: Tempo = project.tempo;
    let mut events = Vec::with_capacity(hits.len());
    for (offset, hit) in hits {
        let Some(&sound) = sound_of.get(&hit.key) else { continue };
        let key = project.key(hit.key).expect("validated");
        let start = offset + hit.at;
        let at = tempo.tick_to_frame(start, rate);
        let Ok(placed) = u64::try_from(at as i64 + shift) else { continue };
        let mut ev = SceneEvent::new(placed, sound);
        if key.trigger == Trigger::Gate
            && let Some(len) = hit.length
        {
            ev = ev.with_gate(tempo.tick_to_frame(start + len, rate).saturating_sub(at).max(1));
        }
        events.push(ev);
    }
    events
}

/// What a live looping scene plays.
#[derive(Debug, Clone, PartialEq)]
pub enum LoopSource {
    /// The step loop.
    Loop,
    /// One recorded pass, looped.
    Pass(PassId),
    /// The whole timeline (muted passes silent), looped over its length: song mode.
    Timeline,
    /// The arrangement (R2b), looped over its length.
    Arrangement,
    /// These hits over a loop of `loop_beats` beats: what a recording is built on while it plays.
    Hits { hits: Vec<Hit>, loop_beats: u16 },
}

/// A looping scene for the live engine and what a caller needs to place a press in it.
pub struct LoopingScene {
    pub scene: Scene,
    /// Which scene sound each key plays (the sound index of a press).
    pub sound_of: BTreeMap<KeyId, u32>,
    /// The loop length in frames.
    pub loop_frames: u64,
    /// The loop length in ticks.
    pub loop_ticks: Tick,
    /// The song tick at the scene's frame 0 (0 but for a loop range: see [`looping_scene_region`]; negative for a lead-in).
    pub origin_ticks: i64,
    /// The song frame at the scene's frame 0.
    pub origin_frames: i64,
    /// The whole song's length in ticks (the loop's, but for a loop range).
    pub song_ticks: Tick,
}

/// A looping scene of `source` for the live engine.
///
/// The loop is a whole number of frames, `round(loop ticks to frames)`: at most half a frame different from the exact length, so the live
/// tempo is within one part in `2 * loop frames` of the nominal one. Events inside the loop are on their exact frames.
pub fn looping_scene(
    project: &Project,
    store: &dyn ContentStore,
    registry: &Registry,
    spec: &RenderSpec,
    source: &LoopSource,
) -> Result<LoopingScene, CoreError> {
    looping_scene_with(project, spec, source, &mut |key| key_sound(project, key, store, registry, spec))
}

/// Like [`looping_scene`], with `supply` giving each key's sound.
pub fn looping_scene_with(
    project: &Project,
    spec: &RenderSpec,
    source: &LoopSource,
    supply: &mut dyn FnMut(KeyId) -> Result<Option<Waveform>, CoreError>,
) -> Result<LoopingScene, CoreError> {
    looping_scene_backed(project, spec, source, supply, None)
}

/// Like [`looping_scene_with`], with the project's backing track (`backing`, already prepared in `spec`'s format) playing in the
/// arrangement and the song: the loop is as long as the longer of the two, to the whole bar, so the track plays through.
pub fn looping_scene_backed(
    project: &Project,
    spec: &RenderSpec,
    source: &LoopSource,
    supply: &mut dyn FnMut(KeyId) -> Result<Option<Waveform>, CoreError>,
    backing: Option<&Prepared>,
) -> Result<LoopingScene, CoreError> {
    looping_scene_full(project, spec, source, supply, backing, None)
}

/// Like [`looping_scene_backed`], with the track also under the loop strip when `under` says from where (the Loop, Newest pass and
/// given-hits sources). Running on, the scene holds as many trips around the loop as the rest of the track takes, the loop's hits in
/// each, so the track plays on without a seam and the hits never drift from it; repeating, the same stretch plays every trip.
pub fn looping_scene_full(
    project: &Project,
    spec: &RenderSpec,
    source: &LoopSource,
    supply: &mut dyn FnMut(KeyId) -> Result<Option<Waveform>, CoreError>,
    backing: Option<&Prepared>,
    under: Option<crate::backing::UnderLoop>,
) -> Result<LoopingScene, CoreError> {
    project.validate()?;
    let under = project
        .backing
        .as_ref()
        .zip(backing)
        .filter(|(b, p)| b.sounds() && p.is_for(b, spec) && matches!(source, LoopSource::Loop | LoopSource::Pass(_) | LoopSource::Hits { .. }))
        .zip(under);
    let backed = project
        .backing
        .as_ref()
        .zip(backing)
        .filter(|(b, p)| b.sounds() && p.is_for(b, spec) && matches!(source, LoopSource::Timeline | LoopSource::Arrangement));
    let (hits, loop_ticks): (Vec<(Tick, Hit)>, Tick) = match source {
        LoopSource::Loop => {
            let p = placement(project, &Target::Loop { repeats: 1 })?;
            (p.hits, p.span_ticks)
        }
        LoopSource::Pass(id) => {
            let p = placement(project, &Target::Pass(*id))?;
            (p.hits, p.span_ticks)
        }
        LoopSource::Timeline => {
            let p = placement(project, &Target::Timeline)?;
            if p.span_ticks == 0 && backed.is_none() {
                return Err(invalid("the timeline is empty: record a pass first"));
            }
            (p.hits, p.span_ticks)
        }
        LoopSource::Arrangement => {
            let p = placement(project, &Target::Arrangement)?;
            if p.span_ticks == 0 && backed.is_none() {
                return Err(invalid("the arrangement is empty: add a saved loop to it first"));
            }
            (p.hits, p.span_ticks)
        }
        LoopSource::Hits { hits, loop_beats } => {
            if *loop_beats == 0 {
                return Err(invalid("a loop has at least one beat"));
            }
            let ticks = u64::from(*loop_beats) * u64::from(crate::time::TICKS_PER_BEAT);
            if let Some(h) = hits.iter().find(|h| h.at >= ticks || project.key(h.key).is_none()) {
                return Err(invalid(format!("a hit on key {} at tick {} does not fit the loop", h.key.0, h.at)));
            }
            (hits.iter().map(|h| (0, *h)).collect(), ticks)
        }
    };
    let (hits, loop_ticks) = match under {
        Some(((b, p), u)) if !u.repeat && loop_ticks > 0 => {
            let trip = project.tempo.tick_to_frame(loop_ticks, spec.sample_rate).max(1);
            let trips = p.end_frame(b).saturating_sub(u.from_frame).div_ceil(trip).clamp(1, crate::backing::MAX_RUN_TRIPS);
            let all = (0..trips).flat_map(|t| hits.iter().map(move |(at, h)| (at + t * loop_ticks, *h))).collect();
            (all, loop_ticks * trips)
        }
        _ => (hits, loop_ticks),
    };
    let (mut sounds, sound_of) = key_sounds_with(project, supply)?;
    let mut events = hit_events(project, &hits, &sound_of, spec.sample_rate);
    let loop_ticks = match backed {
        Some((b, p)) => loop_ticks.max(crate::backing::span_ticks(p, b, project.tempo)),
        None => loop_ticks,
    };
    let loop_frames = project.tempo.tick_to_frame(loop_ticks, spec.sample_rate).max(1);
    if let Some((b, p)) = backed {
        let (extra_sounds, extra_events) = p.scene_parts(b, sounds.len() as u32, loop_frames);
        sounds.extend(extra_sounds);
        events.extend(extra_events);
    }
    if let Some(((b, p), u)) = under {
        let (extra_sounds, extra_events) = p.scene_parts_from(b, sounds.len() as u32, u.from_frame, loop_frames);
        sounds.extend(extra_sounds);
        events.extend(extra_events);
    }
    let scene = Scene::new(spec.sample_rate, spec.channels, sounds, events, spec.release_frames())?.with_loop(loop_frames)?;
    Ok(LoopingScene { scene, sound_of, loop_frames, loop_ticks, origin_ticks: 0, origin_frames: 0, song_ticks: loop_ticks })
}

/// A loop range played in the arrangement or the song: song ticks `[start, end)` (see [`crate::model::LoopRange`]). `before` is for a
/// start ahead of the range: the scene leads in from the song's start and then goes round the range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneRegion {
    pub start: Tick,
    pub end: Tick,
    pub before: bool,
}

/// How many trips round the range a lead-in scene holds after the song reaches it (it is swapped for the range's own scene in the
/// first of them).
pub const LEAD_IN_TRIPS: i64 = 3;

/// The arrangement or the song (`source`) going round `region`, with the backing track. The range's own scene is the range and nothing
/// else, looping. A lead-in scene (`region.before`) starts `k` range lengths before the range (the fewest that reach back past the
/// song's start), so a frame of it is the same frame of the range's scene modulo the range's length: swapping one for the other
/// (which keeps the transport's frame modulo the new loop) lands on the same sample, without a seam. Every trip is the range's own
/// events shifted by whole range lengths in frames, so nothing drifts.
pub fn looping_scene_region(
    project: &Project,
    spec: &RenderSpec,
    source: &LoopSource,
    supply: &mut dyn FnMut(KeyId) -> Result<Option<Waveform>, CoreError>,
    backing: Option<&Prepared>,
    region: SceneRegion,
) -> Result<LoopingScene, CoreError> {
    project.validate()?;
    let target = match source {
        LoopSource::Timeline => Target::Timeline,
        LoopSource::Arrangement => Target::Arrangement,
        _ => return Err(invalid("a loop range plays only in the arrangement or the song")),
    };
    if region.end <= region.start {
        return Err(invalid("a loop range ends after it starts"));
    }
    let backed = project.backing.as_ref().zip(backing).filter(|(b, p)| b.sounds() && p.is_for(b, spec));
    let placed = placement(project, &target)?;
    let (rate, tempo) = (spec.sample_rate, project.tempo);
    let (s, e) = (region.start, region.end);
    let s_f = tempo.tick_to_frame(s, rate) as i64;
    let len_f = (tempo.tick_to_frame(e, rate) as i64 - s_f).max(1);
    let len_t = e - s;
    let inside: Vec<(Tick, Hit)> = placed.hits.iter().filter(|(o, h)| (s..e).contains(&(o + h.at))).copied().collect();
    let (mut sounds, sound_of) = key_sounds_with(project, supply)?;
    let trip = hit_events_shifted(project, &inside, &sound_of, rate, -s_f);
    let mut events = Vec::new();
    let window = |sounds: &mut Vec<Waveform>, events: &mut Vec<SceneEvent>, shift: i64, lo: i64, hi: i64| {
        if let Some((b, p)) = backed {
            let (xs, xe) = p.scene_parts_window(b, sounds.len() as u32, shift, lo, hi);
            sounds.extend(xs);
            events.extend(xe);
        }
    };
    // k range lengths reach back to the song's start (k = 0: the range starts the song, and there is nothing to lead in with)
    let k = if region.before { (s_f + len_f - 1) / len_f } else { 0 };
    let (trips, origin_frames, origin_ticks) = if k > 0 {
        let o_f = s_f - k * len_f;
        let ahead: Vec<(Tick, Hit)> = placed.hits.iter().filter(|(o, h)| o + h.at < s).copied().collect();
        events.extend(hit_events_shifted(project, &ahead, &sound_of, rate, -o_f));
        window(&mut sounds, &mut events, o_f, 0, k * len_f);
        (LEAD_IN_TRIPS, o_f, s as i64 - k * len_t as i64)
    } else {
        (1, s_f, s as i64)
    };
    for j in 0..trips {
        let at = (k + j) * len_f;
        events.extend(trip.iter().map(|ev| {
            let mut ev = *ev;
            ev.at += at as u64;
            ev
        }));
        window(&mut sounds, &mut events, s_f - at, at, at + len_f);
    }
    events.sort_by_key(|ev| ev.at);
    let loop_frames = ((k + trips) * len_f) as u64;
    let loop_ticks = (k + trips) as u64 * len_t;
    let scene = Scene::new(rate, spec.channels, sounds, events, spec.release_frames())?.with_loop(loop_frames)?;
    let song_ticks = match backed {
        Some((b, p)) => placed.span_ticks.max(crate::backing::span_ticks(p, b, tempo)),
        None => placed.span_ticks,
    };
    Ok(LoopingScene { scene, sound_of, loop_frames, loop_ticks, origin_ticks, origin_frames, song_ticks })
}

/// The step loop as a looping scene for the live engine, and which scene sound each key plays (the sound index of a press).
pub fn loop_scene(
    project: &Project,
    store: &dyn ContentStore,
    registry: &Registry,
    spec: &RenderSpec,
) -> Result<(Scene, BTreeMap<KeyId, u32>), CoreError> {
    let l = looping_scene(project, store, registry, spec, &LoopSource::Loop)?;
    Ok((l.scene, l.sound_of))
}
