//! Editing a project: loading sounds, plugin chains, labels and the per-column export. Plain functions on a [`Project`] that leave it
//! unchanged when they fail. None of this touches the audio thread: a caller re-renders the scene afterwards (`Live::set_source`).

use crate::content::ContentStore;
use crate::error::{CoreError, invalid};
use crate::model::{ChainStep, FollowTempo, InstrumentId, KeyId, Origin, Param, PatternKey, Project, StretchQuality, Trigger};
use crate::render::{RenderSpec, Target, render};
use weirdnet_audio_plugin::{ParamKind, ParamSpec, ParamValue, Registry};
use weirdnet_media::waveform::{WavFormat, Waveform};

fn key_mut(project: &mut Project, key: KeyId) -> Result<&mut PatternKey, CoreError> {
    project.key_mut(key).ok_or_else(|| invalid(format!("there is no key {}", key.0)))
}

/// Loads a WAV into the store and makes it the sound of `key`. The key is named after the sound while its label is still its number.
/// A sound that is not a WAV is refused and nothing changes. Returns the new instrument.
pub fn load_sound(
    project: &mut Project,
    store: &mut dyn ContentStore,
    key: KeyId,
    name: &str,
    wav: &[u8],
    origin: Option<Origin>,
) -> Result<InstrumentId, CoreError> {
    key_mut(project, key)?;
    Waveform::from_wav(wav)?;
    let source = store.put(wav)?;
    let id = project.add_instrument(name, source);
    if let Some(i) = project.instruments.iter_mut().find(|i| i.id == id) {
        i.origin = origin;
    }
    let k = key_mut(project, key)?;
    k.instrument = Some(id);
    if k.label.bytes().all(|b| b.is_ascii_digit()) {
        k.label = name.to_string();
    }
    Ok(id)
}

/// Removes the sound from `key`. The instrument stays if another key uses it, and goes if none does.
pub fn clear_sound(project: &mut Project, key: KeyId) -> Result<(), CoreError> {
    let old = key_mut(project, key)?.instrument.take();
    if let Some(old) = old
        && !project.keys.iter().any(|k| k.instrument == Some(old))
    {
        project.instruments.retain(|i| i.id != old);
    }
    Ok(())
}

pub fn set_label(project: &mut Project, key: KeyId, label: &str) -> Result<(), CoreError> {
    let label = label.trim();
    if label.is_empty() || label.chars().count() > 32 {
        return Err(invalid("a pad's name is 1 to 32 characters"));
    }
    key_mut(project, key)?.label = label.to_string();
    Ok(())
}

/// Turns follow-tempo on or off for the instrument `key` plays. Turning it on records the current tempo as the one the sound was made at, so the
/// sound is unchanged now and stretches as the tempo moves away from it.
pub fn set_follow_tempo(project: &mut Project, key: KeyId, on: bool, quality: StretchQuality) -> Result<(), CoreError> {
    let bpm = project.tempo.bpm;
    let inst = key_mut(project, key)?.instrument.ok_or_else(|| invalid(format!("key {} has no sound", key.0)))?;
    let inst = project.instruments.iter_mut().find(|i| i.id == inst).ok_or_else(|| invalid(format!("key {} uses a missing instrument", key.0)))?;
    inst.follow_tempo = on.then_some(FollowTempo { reference_bpm: bpm, quality });
    Ok(())
}

/// Whether the sound of `key` follows the tempo, and from which tempo.
pub fn follow_tempo_of(project: &Project, key: KeyId) -> Option<FollowTempo> {
    let inst = project.key(key)?.instrument?;
    project.instrument(inst)?.follow_tempo
}

pub fn set_trigger(project: &mut Project, key: KeyId, trigger: Trigger) -> Result<(), CoreError> {
    key_mut(project, key)?.trigger = trigger;
    Ok(())
}

fn step_mut(project: &mut Project, key: KeyId, index: usize) -> Result<&mut ChainStep, CoreError> {
    key_mut(project, key)?.chain.get_mut(index).ok_or_else(|| invalid(format!("key {} has no plugin at {index}", key.0)))
}

/// Appends the plugin `plugin` (by registry id) to the key's chain, with default parameters. Returns its index.
pub fn add_plugin(project: &mut Project, registry: &Registry, key: KeyId, plugin: &str) -> Result<usize, CoreError> {
    if registry.get(plugin).is_none() {
        return Err(invalid(format!("there is no plugin {plugin:?}")));
    }
    let k = key_mut(project, key)?;
    k.chain.push(ChainStep::new(plugin));
    Ok(k.chain.len() - 1)
}

pub fn remove_plugin(project: &mut Project, key: KeyId, index: usize) -> Result<(), CoreError> {
    step_mut(project, key, index)?;
    key_mut(project, key)?.chain.remove(index);
    Ok(())
}

/// Moves the plugin at `from` to `to`.
pub fn move_plugin(project: &mut Project, key: KeyId, from: usize, to: usize) -> Result<(), CoreError> {
    let chain = &mut key_mut(project, key)?.chain;
    if from >= chain.len() || to >= chain.len() {
        return Err(invalid(format!("a chain of {} plugins has no place {}", chain.len(), from.max(to))));
    }
    let step = chain.remove(from);
    chain.insert(to, step);
    Ok(())
}

/// Switches a plugin's bypass and returns whether it is now bypassed.
pub fn toggle_bypass(project: &mut Project, key: KeyId, index: usize) -> Result<bool, CoreError> {
    let s = step_mut(project, key, index)?;
    s.bypass = !s.bypass;
    Ok(s.bypass)
}

fn specs<'r>(registry: &'r Registry, plugin: &str) -> Result<&'r [ParamSpec], CoreError> {
    Ok(registry.get(plugin).ok_or_else(|| invalid(format!("there is no plugin {plugin:?}")))?.params())
}

/// A parameter as an interface shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamView {
    pub name: &'static str,
    pub unit: &'static str,
    pub kind: ParamKind,
    pub min: f64,
    pub max: f64,
    pub value: Param,
}

/// The parameters of the plugin at `index` with their current values (defaults for the unset ones).
pub fn params_of(project: &Project, registry: &Registry, key: KeyId, index: usize) -> Result<Vec<ParamView>, CoreError> {
    let k = project.key(key).ok_or_else(|| invalid(format!("there is no key {}", key.0)))?;
    let step = k.chain.get(index).ok_or_else(|| invalid(format!("key {} has no plugin at {index}", key.0)))?;
    Ok(specs(registry, &step.plugin)?
        .iter()
        .map(|s| {
            let value = step.params.get(s.name).cloned().unwrap_or(match &s.default {
                ParamValue::Float(x) => Param::Float(*x),
                ParamValue::Bool(b) => Param::Bool(*b),
                ParamValue::Choice(c) => Param::Choice(c.clone()),
            });
            ParamView { name: s.name, unit: s.unit, kind: s.kind.clone(), min: s.min, max: s.max, value }
        })
        .collect())
}

/// Sets a parameter of the plugin at `index`. A name the plugin does not have, a wrong type or a value out of range is refused.
pub fn set_param(project: &mut Project, registry: &Registry, key: KeyId, index: usize, name: &str, value: Param) -> Result<(), CoreError> {
    let plugin = step_mut(project, key, index)?.plugin.clone();
    let spec = specs(registry, &plugin)?.iter().find(|s| s.name == name).ok_or_else(|| invalid(format!("{plugin} has no parameter {name:?}")))?;
    let ok = match (&spec.kind, &value) {
        (ParamKind::Float, Param::Float(x)) => x.is_finite() && *x >= spec.min && *x <= spec.max,
        (ParamKind::Bool, Param::Bool(_)) => true,
        (ParamKind::Choice(options), Param::Choice(c)) => options.contains(&c.as_str()),
        _ => false,
    };
    if !ok {
        return Err(invalid(format!("{value:?} is not allowed for {plugin} {name}")));
    }
    step_mut(project, key, index)?.params.insert(name.to_string(), value);
    Ok(())
}

/// Moves a parameter one notch: a number by a twentieth of its range (kept in range), a switch flips, a choice goes to the next or
/// previous option. `direction` is positive or negative. Returns the new value.
pub fn nudge_param(project: &mut Project, registry: &Registry, key: KeyId, index: usize, name: &str, direction: i32) -> Result<Param, CoreError> {
    let view =
        params_of(project, registry, key, index)?.into_iter().find(|p| p.name == name).ok_or_else(|| invalid(format!("no parameter {name:?}")))?;
    let next = match (&view.kind, &view.value) {
        (ParamKind::Float, Param::Float(x)) => {
            let step = (view.max - view.min) / 20.0;
            Param::Float((x + step * f64::from(direction.signum())).clamp(view.min, view.max))
        }
        (ParamKind::Bool, Param::Bool(b)) => Param::Bool(!b),
        (ParamKind::Choice(options), Param::Choice(c)) => {
            let at = options.iter().position(|o| *o == c).unwrap_or(0);
            let n = options.len();
            let to = if direction >= 0 { (at + 1) % n } else { (at + n - 1) % n };
            Param::Choice(options[to].to_string())
        }
        _ => return Err(invalid("the parameter's value has the wrong type")),
    };
    set_param(project, registry, key, index, name, next.clone())?;
    Ok(next)
}

/// The processed sound of `key` as a WAV: the per-column export, what the pad plays.
pub fn export_key(
    project: &Project,
    store: &dyn ContentStore,
    registry: &Registry,
    key: KeyId,
    spec: &RenderSpec,
    format: WavFormat,
) -> Result<Vec<u8>, CoreError> {
    let wave = render(project, store, registry, spec, &Target::Key(key), crate::render::Tail::Keep)?;
    Ok(wave.to_wav(format))
}

/// `buckets` peak values (0 to 1, the largest absolute sample in each slice) for a waveform preview. An empty sound gives all zeros.
pub fn peaks(wave: &Waveform, buckets: usize) -> Vec<f32> {
    let buckets = buckets.max(1);
    let ch = usize::from(wave.channels()).max(1);
    let frames = wave.samples().len() / ch;
    let mut out = vec![0.0f32; buckets];
    if frames == 0 {
        return out;
    }
    for (i, frame) in wave.samples().chunks(ch).enumerate() {
        let b = (i * buckets / frames).min(buckets - 1);
        let m = frame.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        out[b] = out[b].max(m.min(1.0));
    }
    out
}

/// Peaks of a key's raw sound (before its chain), for the column's preview. `None` for a key with no sound.
pub fn key_peaks(project: &Project, store: &dyn ContentStore, key: KeyId, buckets: usize) -> Result<Option<Vec<f32>>, CoreError> {
    let k = project.key(key).ok_or_else(|| invalid(format!("there is no key {}", key.0)))?;
    let Some(inst) = k.instrument.and_then(|i| project.instrument(i)) else { return Ok(None) };
    let wave = Waveform::from_wav(&store.get(&inst.source)?)?;
    Ok(Some(peaks(&wave, buckets)))
}
