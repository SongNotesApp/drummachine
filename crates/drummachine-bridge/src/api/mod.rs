//! The API Dart sees. Everything here is a command or a read of the session; no audio or project logic lives in Dart.
//! Commands that can fail leave their message in the next [`Snapshot::message`].

use crate::host;
use drummachine_core::Grid;
use drummachine_core::SavedId;
use drummachine_core::model::{MAX_KEYS, Param, PassId};
use drummachine_session::session::{Field, RecState, Session, View, number_text};
use flutter_rust_bridge::frb;
use std::path::PathBuf;
use weirdnet_audio_plugin::ParamKind;

/// One pad as the UI draws it.
pub struct PadInfo {
    pub label: String,
    /// Held by a finger or a key, or still sounding.
    pub lit: bool,
    pub gate: bool,
    pub has_sound: bool,
    pub follows: bool,
}

/// Everything the UI draws, read in one call.
pub struct Snapshot {
    pub bpm: f64,
    pub playing: bool,
    pub armed: bool,
    pub recording: bool,
    /// Where the loop is, 0 to 1; -1 when the position is unknown.
    pub playhead: f64,
    /// The playhead in beats from the start of what is playing (parked while stopped); -1 when unknown.
    pub playhead_beats: f64,
    pub steps: u32,
    pub beats: u32,
    pub subdivision: u32,
    pub pads: Vec<PadInfo>,
    /// Row-major: pad 0's steps first. `pads.len() * steps` entries.
    pub grid: Vec<bool>,
    pub passes: u32,
    pub stretching: u32,
    pub dirty: bool,
    /// The last thing the app has to say (an error, "Exported ..."); empty when nothing.
    pub message: String,
    /// What audio output is running.
    pub audio: String,
    /// "loop", "newest", "song" or "arrangement".
    pub view: String,
    /// The loop's length in whole bars (1 to 16).
    pub bars: u32,
    /// The steps per bar as a grid name ("1/16"); empty when the loop is on no offered grid.
    pub resolution: String,
    /// What Undo would take back ("the step change"); empty when there is nothing to undo.
    pub undo_label: String,
    /// The recording delay in milliseconds.
    pub latency_ms: f64,
    /// Why the project cannot be changed; empty when it can.
    pub read_only: String,
    /// The most pads a project can have.
    pub max_pads: u32,
    /// The timeline number of the selected pass the loop strip shows (its hits are edited there); 0 when it shows the step loop.
    pub strip_pass: u32,
    /// The section of bars picked on the strip: its first bar (from 0) and how many bars; `section_bars` is 0 when none is picked.
    pub section_start: u32,
    pub section_bars: u32,
    /// Steps picked for a shorter loop, on the strip's grid: the first step (from 0, through the loop) and how many;
    /// `step_section_steps` is 0 when none. `step_section_text` names it ("Bar 2 beat 3 · 1/64 ×3", "Bar 2 beats 1–2 (2 beats)").
    pub step_section_start: u32,
    pub step_section_steps: u32,
    pub step_section_text: String,
}

/// A pad's settings, for the pad sheet.
pub struct PadDetail {
    pub label: String,
    pub gate: bool,
    pub follows: bool,
    pub has_sound: bool,
    /// Whether the pad is being held on to hear it while its plugins are edited.
    pub auditioning: bool,
    /// The sound's waveform, 0 to 1 per bucket; empty without a sound.
    pub peaks: Vec<f32>,
    pub plugins: Vec<PluginInfo>,
}

/// One plugin in a pad's chain.
pub struct PluginInfo {
    /// The plugin's id ("weirdnet.gain").
    pub id: String,
    /// Its short name ("gain").
    pub name: String,
    pub bypass: bool,
    pub params: Vec<ParamInfo>,
}

/// One setting of a plugin.
pub struct ParamInfo {
    pub name: String,
    pub unit: String,
    /// "float", "bool" or "choice".
    pub kind: String,
    pub min: f64,
    pub max: f64,
    /// The number (float), as a number and as the text a field starts with.
    pub number: f64,
    pub text: String,
    /// On or off (bool).
    pub on: bool,
    /// The chosen name and the names to choose from (choice).
    pub choice: String,
    pub choices: Vec<String>,
}

/// A saved loop in the loop bank (R2b).
pub struct SavedInfo {
    pub id: u32,
    pub name: String,
    pub bars: u32,
    /// Its exact length as words: "2 bars", "3 beats", "3 × 1/64".
    pub length: String,
}

/// A clip on the arrangement (R2b): a saved loop starting on a bar.
pub struct ClipInfo {
    pub index: u32,
    pub saved: u32,
    pub name: String,
    /// The bar it starts on (from 0) and how many bars it lasts.
    pub bar: u32,
    pub bars: u32,
    /// Where it starts and how long it plays, in bars with fractions (a clip may start and end off the bar line).
    pub at: f64,
    pub len: f64,
    /// Its exact length as words.
    pub length: String,
}

/// One choice of Steps per bar for placing clips: "Bar · 1", "1/4 · 4" ... "1/64 · 64".
pub struct DivisionInfo {
    pub steps: u32,
    pub label: String,
}

/// The arrangement as a whole: how clips snap, how long it is (exactly), and the divisions to choose from.
pub struct ArrangementInfo {
    /// Steps a bar is split into when a clip is moved (1 is whole bars); clips, nudges and the loop range snap to it.
    pub division: u32,
    pub divisions: Vec<DivisionInfo>,
    /// Its exact length as words: "2 bars", "2 bars + 3 \u{d7} 1/64", "empty".
    pub length: String,
    /// Its exact length in ticks (3840 a bar).
    pub ticks: i64,
    /// The loop range on its ruler.
    pub loop_range: LoopRangeInfo,
}

/// A loop range on the arrangement's ruler, in ticks (3840 a bar). `set` is false (and the rest empty) when there is none; `on` is
/// whether playback goes round it (turning it off keeps it).
pub struct LoopRangeInfo {
    pub set: bool,
    pub on: bool,
    pub start: i64,
    pub end: i64,
    /// What the desktop says of it: "Loop bar 2 to bar 2 + 1/12" (empty when none is set).
    pub label: String,
}

fn loop_range_info(start: u64, end: u64, on: bool) -> LoopRangeInfo {
    LoopRangeInfo { set: true, on, start: start as i64, end: end as i64, label: drummachine_session::session::loop_range_text(start, end) }
}

/// A recorded pass on the timeline.
pub struct PassBlock {
    pub id: u32,
    /// Where it starts and how long it is, in beats.
    pub start: f64,
    pub beats: f64,
    pub muted: bool,
    pub hits: u32,
    /// The selected pass (R2a): it plays alone and the loop strip shows it.
    pub selected: bool,
}

fn snapshot_of(s: &mut Session, audio: &str) -> Snapshot {
    s.poll();
    let (steps, beats, subdivision) = {
        let l = &s.project().loop_;
        (s.strip_steps(), s.strip_beats(), u32::from(l.subdivision))
    };
    let n = s.pad_count();
    let pads = (0..n)
        .map(|i| PadInfo {
            label: s.pad_label(i).to_string(),
            lit: s.is_lit(i),
            gate: s.pad_is_gate(i),
            has_sound: s.pad_has_sound(i),
            follows: s.pad_follows(i),
        })
        .collect();
    let grid = (0..n).flat_map(|p| (0..steps).map(move |st| (p, st))).map(|(p, st)| s.strip_is_on(p, st)).collect();
    let playhead_beats = s.playhead_beats().unwrap_or(-1.0);
    let playhead = s.playhead_beats().map(|b| (b / f64::from(beats.max(1))).rem_euclid(1.0)).unwrap_or(-1.0);
    Snapshot {
        bpm: s.bpm(),
        playing: s.is_playing(),
        armed: s.is_armed(),
        recording: s.rec_state() == RecState::Recording,
        playhead,
        playhead_beats,
        steps,
        beats,
        subdivision,
        pads,
        grid,
        passes: s.project().passes.len() as u32,
        stretching: s.stretching() as u32,
        dirty: s.is_dirty(),
        message: s.message().unwrap_or("").to_string(),
        audio: audio.to_string(),
        view: match s.view() {
            View::Loop => "loop",
            View::Pass => "newest",
            View::Song => "song",
            View::Arrangement => "arrangement",
        }
        .to_string(),
        bars: u32::from(s.bars()),
        resolution: s.resolution().map(|g| g.name().to_string()).unwrap_or_default(),
        undo_label: s.undo_label().unwrap_or("").to_string(),
        latency_ms: s.settings().record.latency_ms,
        read_only: s.read_only().unwrap_or("").to_string(),
        max_pads: MAX_KEYS as u32,
        strip_pass: s.selected_pass().and_then(|id| s.pass_number(id)).unwrap_or(0) as u32,
        section_start: s.bar_section().map_or(0, |(start, _)| u32::from(start)),
        section_bars: s.bar_section().map_or(0, |(_, count)| u32::from(count)),
        step_section_start: s.step_section().map_or(0, |(start, _)| start),
        step_section_steps: s.step_section().map_or(0, |(_, count)| count),
        step_section_text: s.step_section_text().unwrap_or_default(),
    }
}

fn detail_of(s: &Session, pad: usize) -> Option<PadDetail> {
    let key = s.project().keys.get(pad)?;
    let plugins = key
        .chain
        .iter()
        .enumerate()
        .map(|(index, step)| PluginInfo {
            id: step.plugin.clone(),
            name: step.plugin.rsplit('.').next().unwrap_or(&step.plugin).to_string(),
            bypass: step.bypass,
            params: s.params_of(pad, index).unwrap_or_default().into_iter().map(param_info).collect(),
        })
        .collect();
    Some(PadDetail {
        label: key.label.clone(),
        gate: s.pad_is_gate(pad),
        follows: s.pad_follows(pad),
        has_sound: s.pad_has_sound(pad),
        auditioning: s.is_auditioning(pad),
        peaks: s.peaks(pad, 96),
        plugins,
    })
}

fn param_info(p: drummachine_core::edit::ParamView) -> ParamInfo {
    let (kind, choices) = match p.kind {
        ParamKind::Float => ("float", Vec::new()),
        ParamKind::Bool => ("bool", Vec::new()),
        ParamKind::Choice(names) => ("choice", names.iter().map(|n| n.to_string()).collect()),
    };
    let (number, on, choice) = match &p.value {
        Param::Float(x) => (*x, false, String::new()),
        Param::Bool(b) => (0.0, *b, String::new()),
        Param::Choice(c) => (0.0, false, c.clone()),
    };
    ParamInfo {
        name: p.name.to_string(),
        unit: p.unit.to_string(),
        kind: kind.to_string(),
        min: p.min,
        max: p.max,
        number,
        text: if kind == "float" { number_text((number * 1000.0).round() / 1000.0) } else { String::new() },
        on,
        choice,
        choices,
    }
}

/// The plugin setting called `name` at `index` on `pad`, with its name as the plugin spells it (the typed field needs that).
fn param_name(s: &Session, pad: usize, index: usize, name: &str) -> Option<&'static str> {
    s.params_of(pad, index).ok()?.into_iter().find(|p| p.name == name).map(|p| p.name)
}

/// Starts the engine and the audio output (once; later calls return the same description). `files_dir` is the app's private files
/// folder: the project is kept in `files_dir/project` and the settings in `files_dir/settings.json`. `silent` skips the audio
/// device (for tests). Returns what output is running, or an error message.
#[frb(sync)]
pub fn start_engine(files_dir: String, silent: bool) -> Result<String, String> {
    host::start(PathBuf::from(files_dir), silent)
}

/// The state to draw. Also advances the session (transport, recording, stretch jobs).
#[frb(sync)]
pub fn snapshot() -> Result<Snapshot, String> {
    host::call(|h| {
        let audio = h.audio.clone();
        snapshot_of(&mut h.session, &audio)
    })
}

/// A finger went down on a pad. Each pad holds one finger; fingers on different pads sound together.
#[frb(sync)]
pub fn pad_down(pad: u32) -> Result<(), String> {
    host::call(move |h| h.session.touch_down(pad as usize))
}

/// The finger on a pad lifted, or the system cancelled the touch.
#[frb(sync)]
pub fn pad_up(pad: u32) -> Result<(), String> {
    host::call(move |h| h.session.touch_up(pad as usize))
}

/// Lets go of every held pad, audition holds too (the app went to the background).
#[frb(sync)]
pub fn release_all() -> Result<(), String> {
    host::call(|h| {
        h.session.release_touches();
        h.session.release_audition();
    })
}

/// Holds pad `pad` on (or lets it go) so it sounds while its plugins are edited; a change to a plugin on a held pad retriggers it.
#[frb(sync)]
pub fn set_audition(pad: u32, held: bool) -> Result<(), String> {
    host::call(move |h| {
        h.session.set_audition(pad as usize, held);
    })
}

#[frb(sync)]
pub fn toggle_play() -> Result<(), String> {
    host::call(|h| h.session.toggle_play())
}

#[frb(sync)]
pub fn stop() -> Result<(), String> {
    host::call(|h| h.session.stop())
}

/// Seeks the playhead to `beats` from the start of what is playing, snapped to a beat, or to a bar when `to_bar`.
#[frb(sync)]
pub fn seek_beats(beats: f64, to_bar: bool) -> Result<(), String> {
    host::call(move |h| h.session.seek_beats_snapped(beats, to_bar))
}

#[frb(sync)]
pub fn toggle_arm() -> Result<(), String> {
    host::call(|h| h.session.toggle_arm())
}

#[frb(sync)]
pub fn undo_pass() -> Result<(), String> {
    host::call(|h| {
        if !h.session.undo_pass() {
            h.session.set_message("No pass to undo");
        }
    })
}

/// Moves the tempo by whole BPM.
#[frb(sync)]
pub fn nudge_bpm(by: i32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.nudge_bpm(by);
        h.session.note(r);
    })
}

/// Sets the tempo from text; a value outside 20 to 400 is limited and the message says so. Returns false for a value that is not a number.
#[frb(sync)]
pub fn set_bpm_text(text: String) -> Result<bool, String> {
    host::call(move |h| h.session.apply_bpm_text(&text))
}

/// Turns step `step` of pad `pad` on or off.
#[frb(sync)]
pub fn toggle_step(pad: u32, step: u32) -> Result<(), String> {
    host::call(move |h| {
        // with a pass selected the click toggles the hit in the pass
        h.session.click_strip(pad as usize, step);
    })
}

#[frb(sync)]
pub fn toggle_gate(pad: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.toggle_gate(pad as usize);
        h.session.note(r);
    })
}

#[frb(sync)]
pub fn toggle_follow(pad: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.toggle_follow(pad as usize);
        h.session.note(r);
    })
}

/// "loop", "newest" or "song": what plays.
#[frb(sync)]
pub fn set_view(view: String) -> Result<(), String> {
    host::call(move |h| {
        let v = match view.as_str() {
            "newest" => View::Pass,
            "song" => View::Song,
            "arrangement" => View::Arrangement,
            _ => View::Loop,
        };
        let r = h.session.set_view(v);
        h.session.note(r);
    })
}

/// Saves the project in the app's files folder (the first save creates it).
#[frb(sync)]
pub fn save_project() -> Result<(), String> {
    host::call(|h| {
        let r = if h.session.folder().is_some() { h.session.save() } else { h.session.save_as(&host::project_dir(&h.files_dir)) };
        if h.session.note(r) {
            h.session.set_message("Saved");
        }
    })
}

/// Exports the mix as a 24-bit WAV file at `path`.
#[frb(sync)]
pub fn export_mix(path: String) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.export_mix(std::path::Path::new(&path));
        h.session.note(r);
    })
}

/// Exports pad `pad`'s processed sound as a 24-bit WAV file at `path`.
#[frb(sync)]
pub fn export_pad(pad: u32, path: String) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.export_pad(pad as usize, std::path::Path::new(&path));
        h.session.note(r);
    })
}

// ---- project files through the system file picker ------------------------------------------------------------------------------

/// A file name for the project: its name with characters file systems refuse replaced, then `extension`.
fn suggested_name(project: &str, extension: &str) -> String {
    let stem: String = project.trim().chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let stem = if stem.trim_matches(['-', '.', ' ']).is_empty() { "beat".to_string() } else { stem };
    format!("{stem}.{extension}")
}

/// The file name the save picker offers for the project (`<name>.songnotes`), or for an export of it (`wav`) or of pad `pad`.
#[frb(sync)]
pub fn suggested_file_name(kind: String, pad: Option<u32>) -> Result<String, String> {
    host::call(move |h| match (kind.as_str(), pad) {
        ("wav", Some(p)) => suggested_name(&h.session.pad_label(p as usize), "wav"),
        ("wav", None) => suggested_name(&h.session.project().name, "wav"),
        _ => suggested_name(&h.session.project().name, drummachine_core::bundle::EXTENSION),
    })
}

/// The project as the bytes of one `.songnotes` file, for the save picker to write. Empty when it cannot be made (the message says why).
#[frb(sync)]
pub fn project_file() -> Result<Vec<u8>, String> {
    host::call(|h| h.session.bundle().unwrap_or_default())
}

/// Opens a `.songnotes` file's bytes (as the picker read them) in place of the current project, which the app's files folder then
/// holds. `name` is the file's name for the message. Returns whether it opened; nothing changes if not.
#[frb(sync)]
pub fn open_project_file(bytes: Vec<u8>, name: String) -> Result<bool, String> {
    host::call(move |h| {
        let opened = h.session.open_bundle(&bytes, &host::project_dir(&h.files_dir), &name);
        h.session.note(opened)
    })
}

/// Renders the mix (or pad `pad`'s sound) as WAV bytes for the save picker to write. Empty when it cannot (the message says why).
#[frb(sync)]
pub fn export_bytes(pad: Option<u32>) -> Result<Vec<u8>, String> {
    host::call(move |h| {
        let tmp = h.files_dir.join("export.tmp.wav");
        let r = match pad {
            Some(p) => h.session.export_pad(p as usize, &tmp),
            None => h.session.export_mix(&tmp),
        };
        let bytes = if h.session.note(r) { std::fs::read(&tmp).unwrap_or_default() } else { Vec::new() };
        let _ = std::fs::remove_file(&tmp);
        if !bytes.is_empty() {
            h.session.set_message("Choose where the export goes");
        }
        bytes
    })
}

/// Shows `text` as the message (what the file picker did: saved, cancelled, failed).
#[frb(sync)]
pub fn show_message(text: String) -> Result<(), String> {
    host::call(move |h| h.session.set_message(text))
}

// ---- the phone panels (P7): undo, the loop's shape, pads, the pad sheet, the timeline --------------------------------------------

/// Takes back the newest change of any kind (a step, a setting, a pad added or removed, a pass); the message says what.
#[frb(sync)]
pub fn undo() -> Result<bool, String> {
    host::call(|h| h.session.undo())
}

/// Moves the loop's length by whole bars (1 to 16).
#[frb(sync)]
pub fn nudge_bars(by: i32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.nudge_bars(by);
        h.session.note(r);
    })
}

/// The step resolutions offered, coarsest first ("1/4" ... "1/16T").
#[frb(sync)]
pub fn resolutions() -> Vec<String> {
    Grid::ALL.iter().map(|g| g.name().to_string()).collect()
}

/// Sets the steps per bar by grid name ("1/8T"); an unknown name leaves it and says so.
#[frb(sync)]
pub fn set_resolution(name: String) -> Result<(), String> {
    host::call(move |h| match Grid::ALL.into_iter().find(|g| g.name() == name) {
        Some(g) => {
            let r = h.session.set_resolution(g);
            h.session.note(r);
        }
        None => h.session.set_message(format!("There is no grid {name}")),
    })
}

/// Types a value: `field` is "tempo", "bars", "latency", "pads", "name" (pad `pad`'s name), "saved" (the name of the saved loop
/// whose id is in `pad`) or "param" (setting `name` of the
/// plugin at `index` on pad `pad`). A value outside its range is limited and the message says so; text that is not a value is
/// refused (false) with a message.
#[frb(sync)]
pub fn type_value(field: String, pad: u32, index: u32, name: String, text: String) -> Result<bool, String> {
    host::call(move |h| {
        let (pad, index) = (pad as usize, index as usize);
        let f = match field.as_str() {
            "tempo" => Field::Tempo,
            "bars" => Field::Bars,
            "latency" => Field::Latency,
            "pads" => Field::Pads,
            "name" => Field::PadName { pad },
            "saved" => Field::SavedName { id: SavedId(pad as u32) },
            "param" => match param_name(&h.session, pad, index, &name) {
                Some(name) => Field::Param { pad, index, name },
                None => {
                    h.session.set_message(format!("There is no setting {name}"));
                    return false;
                }
            },
            other => {
                h.session.set_message(format!("There is no field {other}"));
                return false;
            }
        };
        h.session.apply_typed(f, &text)
    })
}

/// Adds an empty pad at the end (up to `Snapshot::max_pads`). Returns its index.
#[frb(sync)]
pub fn add_pad() -> Result<Option<u32>, String> {
    host::call(|h| {
        let r = h.session.add_pad(None);
        let pad = r.as_ref().ok().map(|p| *p as u32);
        h.session.note(r);
        pad
    })
}

/// Removes pad `pad` with its steps and its hits in passes; Undo brings it back.
#[frb(sync)]
pub fn remove_pad(pad: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.remove_pad(pad as usize);
        h.session.note(r);
    })
}

/// A pad's settings for the pad sheet; None for a pad that does not exist.
#[frb(sync)]
pub fn pad_detail(pad: u32) -> Result<Option<PadDetail>, String> {
    host::call(move |h| detail_of(&h.session, pad as usize))
}

/// The plugins a pad's chain can take, by id.
#[frb(sync)]
pub fn plugin_ids() -> Result<Vec<String>, String> {
    host::call(|h| {
        let mut ids: Vec<String> = h.session.registry().ids().map(str::to_string).collect();
        ids.sort_unstable();
        ids
    })
}

#[frb(sync)]
pub fn add_plugin(pad: u32, id: String) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.add_plugin(pad as usize, &id);
        h.session.note(r);
    })
}

#[frb(sync)]
pub fn remove_plugin(pad: u32, index: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.remove_plugin(pad as usize, index as usize);
        h.session.note(r);
    })
}

/// Moves the plugin at `from` to `to` in pad `pad`'s chain.
#[frb(sync)]
pub fn move_plugin(pad: u32, from: u32, to: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.move_plugin(pad as usize, from as usize, to as usize);
        h.session.note(r);
    })
}

#[frb(sync)]
pub fn toggle_bypass(pad: u32, index: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.toggle_bypass(pad as usize, index as usize);
        h.session.note(r);
    })
}

/// Sets a number setting from a slider (limited to its range).
#[frb(sync)]
pub fn set_param_number(pad: u32, index: u32, name: String, value: f64) -> Result<(), String> {
    host::call(move |h| set_param(h, pad, index, &name, Param::Float(value)))
}

#[frb(sync)]
pub fn set_param_on(pad: u32, index: u32, name: String, on: bool) -> Result<(), String> {
    host::call(move |h| set_param(h, pad, index, &name, Param::Bool(on)))
}

/// Picks one of a choice setting's names.
#[frb(sync)]
pub fn set_param_choice(pad: u32, index: u32, name: String, choice: String) -> Result<(), String> {
    host::call(move |h| set_param(h, pad, index, &name, Param::Choice(choice)))
}

fn set_param(h: &mut host::Host, pad: u32, index: u32, name: &str, value: Param) {
    let value = match (value, h.session.params_of(pad as usize, index as usize).ok().and_then(|ps| ps.into_iter().find(|p| p.name == name))) {
        (Param::Float(x), Some(p)) => Param::Float(x.clamp(p.min, p.max)),
        (v, _) => v,
    };
    let r = h.session.set_param(pad as usize, index as usize, name, value);
    h.session.note(r);
}

/// The recorded passes in timeline order.
#[frb(sync)]
pub fn timeline() -> Result<Vec<PassBlock>, String> {
    host::call(|h| {
        h.session
            .timeline_blocks()
            .into_iter()
            .map(|b| PassBlock {
                id: b.id.0,
                start: b.start,
                beats: b.beats,
                muted: b.muted,
                hits: b.hits as u32,
                selected: h.session.selected_pass() == Some(b.id),
            })
            .collect()
    })
}

/// Clones bar `bar` (from 0) of the loop onto the end as a new last bar (Bars grows by one, up to 16; undoable).
#[frb(sync)]
pub fn clone_bar(bar: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.clone_bar(bar.min(u32::from(u16::MAX)) as u16);
        h.session.note(r);
    })
}

/// Picks bar `bar` (from 0) as the section, or lets go of it when it is the whole section; with `extend` the section stretches
/// from the bar picked first to this one (a long press on the phone).
#[frb(sync)]
pub fn pick_bar(bar: u32, extend: bool) -> Result<(), String> {
    host::call(move |h| {
        h.session.pick_bar(bar.min(u32::from(u16::MAX)) as u16, extend);
    })
}

/// Picks the steps from `from` to `to` (from 0, either order, through the loop, on the strip's grid) for a shorter loop: a tap or a
/// long-press drag over the bar header on the phone. The one picked step again lets go of it.
#[frb(sync)]
pub fn pick_steps(from: u32, to: u32) -> Result<(), String> {
    host::call(move |h| {
        h.session.pick_steps(from, to);
    })
}

/// Saves the picked steps to the bank as a shorter loop of their own, exactly that long (undoable).
#[frb(sync)]
pub fn save_step_section() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.save_step_section("");
        h.session.note(r);
    })
}

/// Lets go of the picked section of bars.
#[frb(sync)]
pub fn clear_bar_section() -> Result<(), String> {
    host::call(|h| h.session.clear_bar_section())
}

/// Moves the picked section `by` bars (negative is earlier), stopping at the ends; it stays picked (undoable).
#[frb(sync)]
pub fn move_bar_section(by: i32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.move_bar_section(by);
        h.session.note(r);
    })
}

/// Saves the picked section to the bank as a loop of its own, named after its bars (undoable).
#[frb(sync)]
pub fn save_bar_section() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.save_bar_section("");
        h.session.note(r);
    })
}

/// Deletes the picked section: later bars move up and the loop gets shorter, keeping one bar (undoable).
#[frb(sync)]
pub fn delete_bar_section() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.delete_bar_section();
        h.session.note(r);
    })
}

/// Selects a pass (it plays alone and the loop strip shows it and edits it); the selected one again, or None, clears it.
#[frb(sync)]
pub fn select_pass(id: Option<u32>) -> Result<(), String> {
    host::call(move |h| {
        h.session.select_pass(id.map(PassId));
    })
}

#[frb(sync)]
pub fn toggle_pass_muted(id: u32) -> Result<(), String> {
    host::call(move |h| {
        h.session.toggle_pass_muted(PassId(id));
    })
}

#[frb(sync)]
pub fn delete_pass(id: u32) -> Result<(), String> {
    host::call(move |h| {
        h.session.delete_pass(PassId(id));
    })
}

/// What the collaborators panel shows on the phone. The phone app does not talk to a collab app yet (desktop only), so this
/// says so rather than showing an empty list as if nobody were there.
#[frb(sync)]
pub fn collab_status() -> String {
    "Not in a session. On the phone, sessions are not built yet: host or join one from the desktop drum machine with the collab app.".to_string()
}

/// The small version text the phone shows: `v1.0.1 · 1a2b3c4` (see the crate's build.rs).
#[frb(sync)]
pub fn version_label() -> String {
    crate::version::LABEL.to_string()
}

/// The About text for the version: `1.0.1 · build 1a2b3c4`, with uncommitted changes or a dev build said.
#[frb(sync)]
pub fn version_about() -> String {
    crate::version::ABOUT.to_string()
}

// ---- the loop bank and the arrangement (R2b) -------------------------------------------------------------------------------

/// The saved loops, in the order they were saved.
#[frb(sync)]
pub fn bank() -> Result<Vec<SavedInfo>, String> {
    host::call(|h| {
        h.session.bank().iter().map(|s| SavedInfo { id: s.id.0, name: s.name.clone(), bars: u32::from(s.bars()), length: s.length_label() }).collect()
    })
}

/// Saves the loop strip to the bank (an empty name gets "Loop N").
#[frb(sync)]
pub fn save_loop(name: String) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.save_loop(&name).map(|_| ());
        h.session.note(r);
    })
}

#[frb(sync)]
pub fn rename_saved(id: u32, name: String) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.rename_saved(SavedId(id), &name);
        h.session.note(r);
    })
}

/// Removes a saved loop and its clips from the arrangement (undoable).
#[frb(sync)]
pub fn delete_saved(id: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.delete_saved(SavedId(id));
        h.session.note(r);
    })
}

/// A tap on a saved loop: while recording it goes into the recording from the next bar, else it loads onto the loop strip.
#[frb(sync)]
pub fn click_saved(id: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.click_saved(SavedId(id));
        h.session.note(r);
    })
}

/// Adds a saved loop to the end of the arrangement.
#[frb(sync)]
pub fn arrange_saved(id: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.arrange_saved(SavedId(id)).map(|_| ());
        h.session.note(r);
    })
}

/// The arrangement's clips, in the order they were placed.
#[frb(sync)]
pub fn arrangement() -> Result<Vec<ClipInfo>, String> {
    host::call(|h| {
        h.session
            .clip_blocks()
            .into_iter()
            .map(|c| {
                let bar = drummachine_core::model::BAR_TICKS as f64;
                let length = h.session.bank().iter().find(|s| s.id == c.saved).map(|s| s.length_label()).unwrap_or_default();
                ClipInfo {
                    index: c.index as u32,
                    saved: c.saved.0,
                    name: c.name,
                    bar: u32::from(c.bar),
                    bars: u32::from(c.bars),
                    at: c.at as f64 / bar,
                    len: c.len as f64 / bar,
                    length,
                }
            })
            .collect()
    })
}

/// How the arrangement snaps clips, how long it is, and the divisions offered.
#[frb(sync)]
pub fn arrangement_info() -> Result<ArrangementInfo, String> {
    host::call(|h| {
        let divisions = drummachine_core::bank::Arrangement::DIVISIONS
            .into_iter()
            .map(|steps| {
                let label = match drummachine_core::Grid::ALL.into_iter().find(|g| u32::from(g.steps_per_beat()) * 4 == u32::from(steps)) {
                    Some(g) => format!("{} \u{b7} {steps}", g.name()),
                    None => "Bar \u{b7} 1".to_string(),
                };
                DivisionInfo { steps: u32::from(steps), label }
            })
            .collect();
        ArrangementInfo {
            division: u32::from(h.session.arrangement_division()),
            divisions,
            length: h.session.arrangement_length_text(),
            ticks: h.session.arrangement_ticks() as i64,
            loop_range: {
                let r = h.session.arrangement_loop_range();
                if r.end > r.start {
                    loop_range_info(r.start, r.end, r.on)
                } else {
                    LoopRangeInfo { set: false, on: r.on, start: 0, end: 0, label: String::new() }
                }
            },
        }
    })
}

/// What a loop range dragged from `start` to `end` ticks would be: snapped to the arrangement's division (either order, at least a
/// step long) and worded the way the desktop words it. Changes nothing.
#[frb(sync)]
pub fn arrangement_loop_preview(start: i64, end: i64) -> Result<LoopRangeInfo, String> {
    host::call(move |h| {
        let (a, b, _) = h.session.arrangement_loop_preview(start.max(0) as u64, end.max(0) as u64);
        loop_range_info(a, b, true)
    })
}

/// Sets the arrangement's loop range to `start` .. `end` ticks (snapped to its division) and turns it on; one Undo.
#[frb(sync)]
pub fn set_arrangement_loop(start: i64, end: i64) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.set_arrangement_loop_ticks(start.max(0) as u64, end.max(0) as u64);
        h.session.note(r);
    })
}

/// Turns the arrangement's loop range on or off, keeping it (with none set, four bars from the playhead's bar); one Undo.
#[frb(sync)]
pub fn toggle_arrangement_loop() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.toggle_arrangement_loop();
        h.session.note(r);
    })
}

/// Takes the arrangement's loop range away; one Undo.
#[frb(sync)]
pub fn clear_arrangement_loop() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.clear_arrangement_loop();
        h.session.note(r);
    })
}

/// Sets the Steps per bar clips snap to (1 is whole bars); one Undo, clips stay put.
#[frb(sync)]
pub fn set_arrangement_division(steps: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = u16::try_from(steps)
            .map_err(|_| drummachine_core::CoreError::Invalid("not a division".into()))
            .and_then(|s| h.session.set_arrangement_division(s));
        h.session.note(r);
    })
}

/// Moves clip `index` to start `at` ticks in (3840 a bar), snapped to the arrangement's division; one Undo.
#[frb(sync)]
pub fn move_clip_to(index: u32, at: i64) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.move_clip_to(index as usize, at.max(0) as u64);
        h.session.note(r);
    })
}

/// Moves clip `index` by `steps` of the arrangement's division (left when negative).
#[frb(sync)]
pub fn nudge_clip_steps(index: u32, steps: i32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.nudge_clip_steps(index as usize, steps);
        h.session.note(r);
    })
}

/// Moves clip `index` by `bars` bars (left when negative).
#[frb(sync)]
pub fn nudge_clip(index: u32, bars: i32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.nudge_clip(index as usize, bars);
        h.session.note(r);
    })
}

#[frb(sync)]
pub fn remove_clip(index: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.remove_clip(index as usize);
        h.session.note(r);
    })
}

/// Starts a fresh starter project (empty passes and arrangement, default tempo and bars). The previous project is not kept for Undo.
#[frb(sync)]
pub fn new_project() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.new_project();
        h.session.note(r);
    })
}

/// The starter-kit sound names a new pad can take.
#[frb(sync)]
pub fn stock_names() -> Result<Vec<String>, String> {
    Ok(drummachine_core::starter::stock_names().iter().map(|s| (*s).to_string()).collect())
}

/// Adds a pad playing a starter-kit sound (`Kick`, `Snare`, and the rest of [`stock_names`]).
#[frb(sync)]
pub fn add_stock_pad(name: String) -> Result<Option<u32>, String> {
    host::call(move |h| {
        let r = h.session.add_stock_pad(&name);
        let pad = r.as_ref().ok().map(|p| *p as u32);
        h.session.note(r);
        pad
    })
}

/// Adds a pad whose sound is the WAV at `path`.
#[frb(sync)]
pub fn add_pad_from_path(path: String) -> Result<Option<u32>, String> {
    host::call(move |h| {
        let r = h.session.add_pad(Some(std::path::Path::new(&path)));
        let pad = r.as_ref().ok().map(|p| *p as u32);
        h.session.note(r);
        pad
    })
}

/// Removes every clip from the arrangement (one Undo).
#[frb(sync)]
pub fn clear_arrangement() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.clear_arrangement();
        h.session.note(r);
    })
}

/// Removes every saved loop and every clip on the arrangement (one Undo).
#[frb(sync)]
pub fn clear_bank() -> Result<(), String> {
    host::call(|h| {
        let r = h.session.clear_bank();
        h.session.note(r);
    })
}

/// Moves the saved loop `id` so it sits at index `to` in the bank (0 is first). One Undo. Clips keep their ids.
#[frb(sync)]
pub fn move_saved(id: u32, to: u32) -> Result<(), String> {
    host::call(move |h| {
        let r = h.session.move_saved(drummachine_core::SavedId(id), to as usize);
        h.session.note(r);
    })
}
