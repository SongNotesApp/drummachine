//! The window's state without the window: a [`Live`] project, the hot key tracker, which pads are held and sounding, recording, and the
//! edits the interface offers.
//!
//! The GPUI view only forwards events here and draws what it reads, so everything that matters is testable with a manual sink.
//! Pieces: this file (input, transport, the clock), `recording` (arm, record a pass, wrap detection) and `ops` (editing, files, keys).

mod audition;
mod backing;
mod bank;
mod bars;
mod compare;
mod follow;
mod history;
mod loop_range;
pub use loop_range::{loop_range_text, position_label, position_text};
mod ops;
mod recording;
mod selection;
mod tempo_import;
mod typing;
mod under_loop;
pub use tempo_import::TempoNotice;
pub use typing::{Field, MAX_LATENCY_MS, number_text};

use drummachine_core::content::ContentStore;
use drummachine_core::hotkeys::{HotkeyMap, HotkeyTracker, Modifiers, PadEvent, PadId};
use drummachine_core::render::LoopSource;
use drummachine_core::settings::Settings;
use drummachine_core::{CoreError, ExportFormat, KeyId, Live, LiveEvent, Project};
use std::collections::BTreeSet;
use std::path::PathBuf;
use weirdnet_audio_plugin::Registry;
use weirdnet_media::ffmpeg::Exec;

pub use backing::{BackingInfo, PEAK_BUCKETS};
pub use bank::{ClipBlock, clip_position_text};
pub use history::MAX_UNDO;
pub use ops::{Block, Conflict};
pub use recording::RecState;

/// Presses whose time to the start of the audio block that applied them is measured (a bounded list).
const MAX_PENDING: usize = 16;

struct Pending {
    at_ns: u64,
}

/// What plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// The step loop.
    Loop,
    /// The newest recorded pass, looped: what the next recording builds on.
    Pass,
    /// The whole timeline, looped over its length.
    Song,
    /// The arrangement of saved loops, looped over its length (R2b).
    Arrangement,
}

/// Something a shortcut asks the window to do that needs a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Save,
    /// Save under a new folder (Ctrl+Shift+S).
    SaveAs,
    /// Open a project folder rather than a file (Ctrl+Shift+O).
    OpenFolder,
    /// Save a copy as one `.songnotes` file (Ctrl+Shift+E).
    SaveBundle,
    Open,
    New,
    Export,
}

/// One session of the drum machine window.
pub struct Session {
    live: Live,
    tracker: HotkeyTracker,
    project: Project,
    store: Box<dyn ContentStore>,
    registry: Registry,
    settings: Settings,
    settings_path: Option<PathBuf>,
    /// What the project is filed under in the settings: its folder once it has one, else its name.
    project_id: String,
    folder: Option<PathBuf>,
    dirty: bool,
    message: Option<String>,
    mouse_pad: Option<PadId>,
    /// Pads held by a finger, one entry per pad (several fingers can hold different pads).
    touched: BTreeSet<PadId>,
    sounding: BTreeSet<KeyId>,
    playing: bool,
    at_start: bool,
    /// The session transport drives playback (collab mode, CA): Play and Stop become requests.
    external: bool,
    transport_request: Option<bool>,
    /// A locate asked for while the session transport drives playback.
    locate_request: Option<f64>,
    view: View,
    /// The pass picked on the timeline (R2a): it plays alone and the loop strip shows it. See `selection`.
    selected: Option<drummachine_core::model::PassId>,
    /// The section of bars picked on the loop strip, as the bar clicked first and the bar it was stretched to (from 0). See `bars`.
    bar_pick: Option<(u16, u16)>,
    /// A run of steps picked over the bar header (from 0, through the loop): the step the drag began on, where it is, and the steps a
    /// beat it was picked at (a pick on another grid no longer shows).
    step_pick: Option<(u32, u32, u8)>,
    /// A saved loop clicked in too late for the recording in progress: it starts the next one (R2b).
    pending_saved: Option<drummachine_core::bank::SavedId>,
    /// Pads held on by audition (a plugin is being edited), a pad waiting for a retrigger and when the last one went out.
    auditioning: BTreeSet<PadId>,
    retrigger_pad: Option<PadId>,
    last_retrigger: Option<u64>,
    armed: bool,
    rec: Option<recording::Active>,
    last_frame: Option<u64>,
    ffmpeg: Option<Box<dyn Exec>>,
    ffmpeg_looked: bool,
    export_format: ExportFormat,
    /// The text being typed into the tempo field, while it is being edited.
    typing: Option<(Field, String)>,
    /// The caret in the typed text and the other end of the selection (the same when nothing is selected), in characters.
    caret: (usize, usize),
    learn: Option<PadId>,
    conflict: Option<Conflict>,
    scratch: Vec<PadEvent>,
    events: Vec<LiveEvent>,
    probe: bool,
    pending: Vec<Pending>,
    samples: Vec<f64>,
    clock: Box<dyn Fn(&Live) -> u64>,
    /// Why the project cannot be edited here (following someone else's session), if so.
    read_only: Option<String>,
    history: Vec<history::Snapshot>,
    /// What the last imported WAV with a beat said its tempo is (see `tempo_import`).
    tempo_notice: Option<TempoNotice>,
    /// The last tempo detection found: the file and the BPM.
    last_found: Option<(String, f64)>,
    /// The backing track under the loop strip: on, repeating, and the song beat it starts from (see `under_loop`).
    loop_backing: bool,
    /// The bank loop shown against the loop strip, for notation only, and whether it has a strip of its own (see `compare`).
    compare: Option<drummachine_core::bank::SavedId>,
    compare_separate: bool,
    loop_backing_repeat: bool,
    song_beat: f64,
    /// The backing track's length and waveform, kept while its audio is the same (see `backing`).
    backing_cache: std::cell::RefCell<Option<(drummachine_core::ContentRef, std::rc::Rc<BackingInfo>)>>,
}

impl Session {
    /// A session for `project` and its audio `store`, already loaded into `live`. `probe` measures press-to-block time (see
    /// [`Session::take_latency_ms`]).
    pub fn new(live: Live, project: Project, store: Box<dyn ContentStore>, probe: bool) -> Session {
        let settings = Settings::default();
        let project_id = project.name.clone();
        let tracker = HotkeyTracker::new(settings.map_for(&project_id, &project));
        Session {
            live,
            tracker,
            project,
            store,
            registry: Registry::with_builtins(),
            settings,
            settings_path: None,
            project_id,
            folder: None,
            dirty: false,
            message: None,
            mouse_pad: None,
            touched: BTreeSet::new(),
            sounding: BTreeSet::new(),
            playing: false,
            at_start: true,
            external: false,
            transport_request: None,
            locate_request: None,
            view: View::Loop,
            selected: None,
            bar_pick: None,
            step_pick: None,
            pending_saved: None,
            auditioning: BTreeSet::new(),
            retrigger_pad: None,
            last_retrigger: None,
            armed: false,
            rec: None,
            last_frame: None,
            ffmpeg: None,
            ffmpeg_looked: false,
            export_format: ExportFormat::Wav,
            typing: None,
            caret: (0, 0),
            learn: None,
            conflict: None,
            scratch: Vec::new(),
            events: Vec::new(),
            probe,
            pending: Vec::new(),
            samples: Vec::new(),
            clock: Box::new(|live| live.engine().now_ns()),
            read_only: None,
            history: Vec::new(),
            tempo_notice: None,
            last_found: None,
            loop_backing: true,
            loop_backing_repeat: false,
            compare: None,
            compare_separate: false,
            song_beat: 0.0,
            backing_cache: std::cell::RefCell::new(None),
        }
    }

    /// Uses `settings` (read from `path`, which is written when keys change) and the project's folder, if it has one.
    pub fn with_settings(mut self, settings: Settings, path: Option<PathBuf>, folder: Option<PathBuf>) -> Session {
        self.settings = settings;
        self.settings_path = path;
        if let Some(f) = folder {
            self.project_id = f.display().to_string();
            self.folder = Some(f);
        }
        self.rebuild_keys();
        self
    }

    /// Replaces the time source for press positions (a test steps it with the audio blocks).
    pub fn with_clock(mut self, clock: impl Fn(&Live) -> u64 + 'static) -> Session {
        self.clock = Box::new(clock);
        self
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn live(&self) -> &Live {
        &self.live
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn live_mut(&mut self) -> &mut Live {
        &mut self.live
    }

    pub fn pad_count(&self) -> usize {
        self.project.keys.len()
    }

    /// The label drawn on pad `i`.
    pub fn pad_label(&self, i: usize) -> &str {
        self.project.keys.get(i).map_or("", |k| k.label.as_str())
    }

    /// The hot key bound to pad `i`, as it is drawn on the pad.
    pub fn pad_key(&self, i: usize) -> Option<&str> {
        self.tracker.map().key_of(PadId(i as u16))
    }

    /// Whether pad `i` is a gate pad.
    pub fn pad_is_gate(&self, i: usize) -> bool {
        self.project.keys.get(i).is_some_and(|k| k.trigger == drummachine_core::Trigger::Gate)
    }

    /// Whether pad `i`'s sound follows the tempo.
    pub fn pad_follows(&self, i: usize) -> bool {
        self.project.keys.get(i).and_then(|k| drummachine_core::edit::follow_tempo_of(&self.project, k.id)).is_some()
    }

    /// How many stretched sounds are still being made in the background.
    pub fn stretching(&self) -> usize {
        self.live.stretch_pending()
    }

    /// Whether pad `i` has a sound.
    pub fn pad_has_sound(&self, i: usize) -> bool {
        self.live.pad_sounds(PadId(i as u16))
    }

    /// The key id of pad `i`.
    pub fn key_at(&self, i: usize) -> Option<KeyId> {
        self.project.keys.get(i).map(|k| k.id)
    }

    /// Whether pad `i` is drawn lit: held down by key or mouse, or its sound is playing.
    pub fn is_lit(&self, i: usize) -> bool {
        let pad = PadId(i as u16);
        self.tracker.is_held(pad)
            || self.mouse_pad == Some(pad)
            || self.touched.contains(&pad)
            || self.auditioning.contains(&pad)
            || self.live.key_of(pad).is_some_and(|k| self.sounding.contains(&k))
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    pub fn bpm(&self) -> f64 {
        self.project.tempo.bpm
    }

    pub fn view(&self) -> View {
        self.view
    }

    /// The project has changes that are not saved.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// The folder the project was opened from or last saved to.
    pub fn folder(&self) -> Option<&std::path::Path> {
        self.folder.as_deref()
    }

    /// The last thing worth telling the user (an error or a result), until something replaces it.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    /// Records the failure of `result` as the message and returns whether it succeeded.
    pub fn note<T>(&mut self, result: Result<T, CoreError>) -> bool {
        match result {
            Ok(_) => true,
            Err(e) => {
                self.message = Some(e.to_string());
                false
            }
        }
    }

    /// What plays now, as a loop source.
    fn source(&self) -> LoopSource {
        if let Some(id) = self.selected_pass() {
            return LoopSource::Pass(id);
        }
        // saved loops put into the recording play with what it builds on
        if let Some((hits, length)) = self.rec.as_ref().and_then(|a| a.playing()) {
            return LoopSource::Hits { hits, length };
        }
        match self.view {
            View::Loop => LoopSource::Loop,
            View::Pass => match self.project.last_pass() {
                None => LoopSource::Loop,
                Some(p) if p.length == self.project.loop_.length => LoopSource::Pass(p.id),
                // the loop length changed since: the newest pass, its last bar repeated or cut to it, is what plays and what the next
                // recording builds on
                Some(p) => LoopSource::Hits {
                    hits: drummachine_core::extend_last_bar(&p.hits, p.ticks(), self.project.loop_.ticks(), drummachine_core::model::BAR_TICKS),
                    length: self.project.loop_.length,
                },
            },
            View::Song if self.project.timeline.passes.is_empty() => LoopSource::Loop,
            View::Song => LoopSource::Timeline,
            View::Arrangement if !self.arrangement_playable() => LoopSource::Loop,
            View::Arrangement => LoopSource::Arrangement,
        }
    }

    /// Builds the scene for what plays and swaps it in. The transport keeps its place; ringing sounds finish.
    fn resync(&mut self) -> Result<(), CoreError> {
        // a selected pass that is gone (removed, undone, or replaced by a follower update) is no longer selected
        if self.selected.is_some() && self.selected_pass().is_none() {
            self.selected = None;
        }
        let source = self.source();
        self.last_frame = None;
        let under = self.under_loop();
        self.live.set_under_loop(under);
        // a loop range turned on, off or moved changes what a frame means: the transport keeps its place in the song
        let tick = self.song_tick();
        let want = self.region_for(&source, tick);
        let moved = want != self.live.region();
        self.live.set_region(want);
        self.live.set_source(&self.project, self.store.as_ref(), &self.registry, &source)?;
        if moved {
            self.live.locate(self.scene_frame(tick));
        }
        Ok(())
    }

    fn rebuild_keys(&mut self) {
        // pads may be gone or renumbered: audition holds end
        self.release_audition();
        let map: HotkeyMap = self.settings.map_for(&self.project_id, &self.project);
        self.tracker.set_map(map, &mut self.scratch);
        self.dispatch();
    }

    fn dispatch(&mut self) {
        let mut events = std::mem::take(&mut self.scratch);
        for e in events.drain(..) {
            self.tick_transport();
            if self.probe && matches!(e, PadEvent::Press(_)) && self.pending.len() < MAX_PENDING {
                self.pending.push(Pending { at_ns: self.live.engine().now_ns() });
            }
            self.record_event(e);
            self.live.pad_event(e);
        }
        self.scratch = events;
    }

    /// A key went down. `is_held` is the platform's repeat flag (X11 never sets it; the tracker handles repeats itself). Returns a
    /// command that needs a dialog, for the window to carry out.
    pub fn key_down(&mut self, key: &str, mods: Modifiers, is_held: bool) -> Option<Command> {
        if self.typing.is_some() {
            // the repeat of a pad key held since before typing began is not typed
            if self.tracker.map().pad_for(key).is_some_and(|p| self.tracker.is_held(p)) {
                return None;
            }
            self.typing_key(key, mods);
            return None;
        }
        if self.conflict.is_some() && key == "escape" {
            self.cancel_learn();
            self.message = Some("Rebinding cancelled".into());
            return None;
        }
        if self.learn.is_some() {
            if !is_held {
                self.learn_key(key, mods);
            }
            return None;
        }
        if mods.control || mods.platform {
            if is_held {
                return None;
            }
            return match key {
                "s" if mods.shift => Some(Command::SaveAs),
                "s" => Some(Command::Save),
                "o" if mods.shift => Some(Command::OpenFolder),
                "o" => Some(Command::Open),
                "n" => Some(Command::New),
                "e" if mods.shift => Some(Command::SaveBundle),
                "e" => Some(Command::Export),
                "r" => {
                    self.toggle_arm();
                    None
                }
                "z" => {
                    self.undo();
                    None
                }
                _ => None,
            };
        }
        match key {
            "space" if !mods.is_shortcut() => {
                if !is_held {
                    self.toggle_play();
                }
                return None;
            }
            "home" if !mods.is_shortcut() => {
                self.rewind();
                return None;
            }
            // L toggles the loop range, unless a pad plays on it
            "l" if !mods.is_shortcut() && self.tracker.map().pad_for(key).is_none() => {
                if !is_held {
                    let r = self.toggle_loop_range();
                    self.note(r);
                }
                return None;
            }
            "up" | "down" if !mods.is_shortcut() => {
                let step = if key == "up" { 1 } else { -1 };
                let r = self.nudge_bpm(step);
                self.note(r);
                return None;
            }
            _ => {}
        }
        self.tracker.key_down(key, mods, is_held, &mut self.scratch);
        self.dispatch();
        None
    }

    pub fn key_up(&mut self, key: &str, mods: Modifiers) {
        self.tracker.key_up(key, mods, &mut self.scratch);
        self.dispatch();
    }

    /// The modifier keys changed: held pads are released (the stuck-key rule).
    pub fn modifiers_changed(&mut self, mods: Modifiers) {
        self.tracker.modifiers_changed(mods, &mut self.scratch);
        self.dispatch();
    }

    /// The window lost focus: every held pad is released.
    pub fn focus_lost(&mut self) {
        self.tracker.focus_lost(&mut self.scratch);
        self.release_mouse();
        self.release_touches();
        self.release_audition();
        self.dispatch();
    }

    /// A mouse button went down on pad `i`.
    pub fn mouse_down(&mut self, i: usize) {
        if i >= self.pad_count() {
            return;
        }
        self.release_mouse();
        let pad = PadId(i as u16);
        self.mouse_pad = Some(pad);
        self.scratch.push(PadEvent::Press(pad));
        self.dispatch();
    }

    /// A finger went down on pad `i`. Each pad holds at most one finger; a second finger on a held pad is ignored, and fingers on different
    /// pads sound together.
    pub fn touch_down(&mut self, i: usize) {
        if i >= self.pad_count() {
            return;
        }
        let pad = PadId(i as u16);
        if self.touched.insert(pad) {
            self.scratch.push(PadEvent::Press(pad));
            self.dispatch();
        }
    }

    /// The finger on pad `i` lifted (or the system cancelled the touch): the pad is released, and nothing else is.
    pub fn touch_up(&mut self, i: usize) {
        let pad = PadId(i as u16);
        if self.touched.remove(&pad) {
            self.scratch.push(PadEvent::Release(pad));
            self.dispatch();
        }
    }

    /// Releases every pad a finger holds (the app went to the background).
    pub fn release_touches(&mut self) {
        for pad in std::mem::take(&mut self.touched) {
            self.scratch.push(PadEvent::Release(pad));
        }
        self.dispatch();
    }

    /// The mouse button went up anywhere.
    pub fn mouse_up(&mut self) {
        self.release_mouse();
        self.dispatch();
    }

    fn release_mouse(&mut self) {
        if let Some(pad) = self.mouse_pad.take() {
            self.scratch.push(PadEvent::Release(pad));
        }
    }

    /// Let the session transport drive playback (collab mode, CA). While on, Play, Pause, Stop and Space do not touch
    /// the engine: they leave a request for [`Session::take_transport_request`], and [`Session::show_playing`] reports
    /// what the session does.
    pub fn set_external_transport(&mut self, on: bool) {
        self.external = on;
        self.transport_request = None;
        self.locate_request = None;
    }

    /// Whether the session transport drives playback.
    pub fn external_transport(&self) -> bool {
        self.external
    }

    /// The last Play (`true`) or Stop (`false`) asked for while the session transport drives playback.
    pub fn take_transport_request(&mut self) -> Option<bool> {
        self.transport_request.take()
    }

    /// The session transport is rolling or not (the engine was moved by the follower). Starting from the top while armed
    /// begins the recording, as Play does; stopping ends it and keeps what it has.
    pub fn show_playing(&mut self, rolling: bool) {
        if rolling == self.playing {
            return;
        }
        self.last_frame = None;
        if rolling {
            if self.at_start && self.armed && self.rec.is_none() {
                self.start_recording();
            }
            self.at_start = false;
        } else {
            if let Some(active) = self.rec.take() {
                self.finish_recording(active);
            }
            self.at_start = true;
        }
        self.playing = rolling;
    }

    pub fn toggle_play(&mut self) {
        if self.external {
            self.transport_request = Some(!self.playing);
            return;
        }
        if self.playing {
            self.live.pause();
            self.last_frame = None;
        } else {
            self.live.play();
            self.last_frame = None;
            // Playing from the start while armed begins the recording on that bar.
            if self.at_start && self.armed && self.rec.is_none() {
                self.start_recording();
            }
            self.at_start = false;
        }
        self.playing = !self.playing;
    }

    /// Stops and returns to the start. A recording in progress ends here and keeps what it has.
    pub fn stop(&mut self) {
        if self.external {
            self.transport_request = Some(false);
            return;
        }
        if let Some(active) = self.rec.take() {
            self.finish_recording(active);
        }
        self.live.stop();
        if self.live.region().is_some() {
            self.locate_song(0);
        }
        self.playing = false;
        self.at_start = true;
        self.last_frame = None;
    }

    /// Seeks the playhead to `beats` from the start of what is playing, snapped to a beat.
    /// While stopped this is the start position; while playing the engine locates there (sounding voices finish, so the jump is clean).
    /// In a collab session this becomes a request for [`Session::take_locate_request`].
    pub fn seek_beats(&mut self, beats: f64) {
        self.seek_beats_snapped(beats, false);
    }

    /// Seeks, snapped to a beat, or to a bar when `to_bar`.
    pub fn seek_beats_snapped(&mut self, beats: f64, to_bar: bool) {
        // a beat, or a step of the arrangement's division when it is finer than whole bars and the arrangement plays
        let fine = if self.view == View::Arrangement && self.arrangement_division() > 1 {
            f64::from(drummachine_core::BEATS_PER_BAR) / f64::from(self.arrangement_division())
        } else {
            1.0
        };
        let unit = if to_bar { f64::from(drummachine_core::BEATS_PER_BAR) } else { fine };
        let mut beats = if beats.is_finite() { (beats / unit).round() * unit } else { 0.0 };
        if beats < 0.0 {
            beats = 0.0;
        }
        let loop_ticks = self.live.song_ticks();
        if loop_ticks > 0 {
            let max = loop_ticks as f64 / f64::from(drummachine_core::time::TICKS_PER_BEAT);
            if beats >= max {
                beats = (max - unit).max(0.0);
            }
        }
        self.note_song_beat(Some(beats));
        if self.external {
            self.locate_request = Some(beats);
            return;
        }
        let tick = (beats * f64::from(drummachine_core::time::TICKS_PER_BEAT)).round() as drummachine_core::time::Tick;
        self.locate_song(tick);
        self.at_start = tick == 0;
        self.last_frame = None;
    }

    /// The last locate asked for while the session transport drives playback.
    pub fn take_locate_request(&mut self) -> Option<f64> {
        self.locate_request.take()
    }

    /// Reads what the audio thread reported and follows the loop. Returns whether anything drawn changed.
    pub fn poll(&mut self) -> bool {
        self.events.clear();
        self.live.poll(&mut self.events);
        let mut changed = false;
        for e in &self.events {
            match e {
                LiveEvent::KeyStarted(k) => changed |= self.sounding.insert(*k),
                LiveEvent::KeyEnded(k) => changed |= self.sounding.remove(k),
                LiveEvent::Rejected(_) => {}
            }
        }
        if self.live.poll_stretch() {
            match self.resync() {
                Ok(()) => changed = true,
                Err(e) => self.message = Some(e.to_string()),
            }
        }
        self.flush_retrigger();
        let before = (self.rec.is_some(), self.project.passes.len(), self.view);
        self.tick_transport();
        changed |= before != (self.rec.is_some(), self.project.passes.len(), self.view);
        if self.probe && !self.pending.is_empty() {
            let t = self.live.timing();
            let rate = f64::from(t.sample_rate);
            let period_ns = (f64::from(t.block_frames) / rate * 1e9) as u64;
            // The first block that started after a press is the one that applied it, if it started within about a block of it.
            self.pending.retain(|p| {
                if t.callback_ns < p.at_ns {
                    return true;
                }
                let delta = t.callback_ns - p.at_ns;
                if delta <= period_ns + period_ns / 2 {
                    self.samples.push(delta as f64 / 1e6);
                }
                false
            });
        }
        changed
    }

    /// The press-to-block times measured since the last call, in milliseconds: from the press being handled to the start of the audio block
    /// that applied it. The device's own output latency comes after this.
    pub fn take_latency_ms(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.samples)
    }

    /// Where the loop is now, in beats from its start, for the playhead. Also the parked start position while stopped. `None` before a project is set.
    pub fn playhead_beats(&self) -> Option<f64> {
        let pos = self.live.position_at((self.clock)(&self.live), 0)?;
        Some((self.live.origin_ticks() + pos.tick as i64).max(0) as f64 / f64::from(drummachine_core::time::TICKS_PER_BEAT))
    }

    /// Follows the transport: a drop in the loop position means the loop wrapped, which is when a recording starts or ends.
    fn tick_transport(&mut self) {
        let now = (self.clock)(&self.live);
        let Some(pos) = self.live.position_at(now, 0) else { return };
        if !pos.playing {
            self.last_frame = None;
            return;
        }
        let wrapped = self.last_frame.is_some_and(|prev| pos.frame < prev);
        if wrapped {
            self.on_wrap();
        }
        self.last_frame = Some(pos.frame);
        if wrapped || self.live.region().is_some() {
            self.follow_region(wrapped);
        }
    }
}

#[cfg(test)]
mod tests;
