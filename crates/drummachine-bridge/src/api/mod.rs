//! The API Dart sees. Everything here is a command or a read of the session; no audio or project logic lives in Dart.
//! Commands that can fail leave their message in the next [`Snapshot::message`].

use crate::host;
use drummachine_session::session::{RecState, Session, View};
use flutter_rust_bridge::frb;
use std::path::PathBuf;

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
    /// Where the loop is, 0 to 1; -1 when nothing plays.
    pub playhead: f64,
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
    /// "loop", "newest" or "song".
    pub view: String,
}

fn snapshot_of(s: &mut Session, audio: &str) -> Snapshot {
    s.poll();
    let (steps, beats, subdivision) = {
        let l = &s.project().loop_;
        (l.steps(), u32::from(l.beats), u32::from(l.subdivision))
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
    let grid = (0..n).flat_map(|p| (0..steps).map(move |st| (p, st))).map(|(p, st)| s.step_is_on(p, st)).collect();
    let playhead = if s.is_playing() { s.playhead_beats().map(|b| (b / f64::from(beats.max(1))).rem_euclid(1.0)).unwrap_or(-1.0) } else { -1.0 };
    Snapshot {
        bpm: s.bpm(),
        playing: s.is_playing(),
        armed: s.is_armed(),
        recording: s.rec_state() == RecState::Recording,
        playhead,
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
        }
        .to_string(),
    }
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

/// Lets go of every held pad (the app went to the background).
#[frb(sync)]
pub fn release_all() -> Result<(), String> {
    host::call(|h| h.session.release_touches())
}

#[frb(sync)]
pub fn toggle_play() -> Result<(), String> {
    host::call(|h| h.session.toggle_play())
}

#[frb(sync)]
pub fn stop() -> Result<(), String> {
    host::call(|h| h.session.stop())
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
        let r = h.session.toggle_step(pad as usize, step);
        h.session.note(r);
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
