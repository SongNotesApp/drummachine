//! Editing the project from the interface: sounds, chains, steps, tempo, passes, files and pad keys. Each edit that changes what plays
//! rebuilds the scene (off the audio thread) and swaps it in; a failed edit leaves the project as it was and sets the message.

use super::{Session, View, history};
use drummachine_core::edit;
use drummachine_core::file;
use drummachine_core::hotkeys::{BindError, Modifiers, PadId};
use drummachine_core::model::{Origin, Param, PassId};
use drummachine_core::quantize::Grid;
use drummachine_core::render::{RenderSpec, Tail, Target, render};
use drummachine_core::{CoreError, ExportFormat, KeyId, RemovedPad, Resnapped, Trigger};
use std::path::{Path, PathBuf};
use weirdnet_media::ffmpeg::Exec;

/// A key the user asked for that another pad already has, waiting for the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub key: String,
    pub pad: PadId,
    pub other: PadId,
}

/// Exports are stereo at 48 kHz in 24 bits.
const EXPORT: RenderSpec = RenderSpec::new(48_000, 2);

/// A path's file name, for messages.
fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn key_id(s: &Session, pad: usize) -> Result<KeyId, CoreError> {
    s.key_at(pad).ok_or_else(|| CoreError::Invalid(format!("there is no pad {}", pad + 1)))
}

impl Session {
    /// Runs an edit that changes the project, then rebuilds what plays. The project is put back if the edit or the rebuild fails;
    /// otherwise the project as it was is kept for undo under `what`.
    pub(super) fn edit<T>(&mut self, what: &str, f: impl FnOnce(&mut Session) -> Result<T, CoreError>) -> Result<T, CoreError> {
        self.edit_keeping(what, false, f)
    }

    /// [`Session::edit`] for a change that moves pad keys too (adding or removing a pad, `keys`): undo puts the keys back with it.
    fn edit_keeping<T>(&mut self, what: &str, keys: bool, f: impl FnOnce(&mut Session) -> Result<T, CoreError>) -> Result<T, CoreError> {
        if let Some(e) = self.refused() {
            return Err(e);
        }
        let before = self.project.clone();
        let filed = keys.then(|| self.filed_keys());
        let result = f(self).and_then(|v| self.resync().map(|()| v));
        match result {
            Ok(v) => {
                self.dirty = true;
                self.remember(what, before, filed);
                Ok(v)
            }
            Err(e) => {
                self.project = before;
                let _ = self.resync();
                self.message = Some(e.to_string());
                Err(e)
            }
        }
    }

    // ---- tempo, loop, pads -------------------------------------------------------------------------------------------------

    /// Sets the tempo. A recording in progress is discarded: its ticks would not match the new loop length.
    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), CoreError> {
        self.edit(history::TEMPO, |s| {
            s.discard_recording();
            s.project.set_tempo(bpm)
        })
    }

    /// Moves the tempo by whole BPM.
    pub fn nudge_bpm(&mut self, by: i32) -> Result<(), CoreError> {
        let bpm = (self.project.tempo.bpm + f64::from(by)).clamp(drummachine_core::time::Tempo::MIN_BPM, drummachine_core::time::Tempo::MAX_BPM);
        self.set_bpm(bpm)
    }

    pub fn set_pad_count(&mut self, count: usize) -> Result<(), CoreError> {
        let r = self.edit("the pad count change", |s| {
            s.discard_recording();
            s.project.set_pad_count(count)
        });
        self.rebuild_keys();
        r
    }

    /// Sets the step resolution, the loop's steps per bar (1/16 is 16): the strip, the keyboard's snap and what plays follow it.
    /// Loop steps off a coarser grid move to its nearest step (see `Project::set_resolution`); recorded passes are left as played.
    pub fn set_resolution(&mut self, grid: Grid) -> Result<Resnapped, CoreError> {
        let r = self.edit("the steps per bar change", |s| s.project.set_resolution(grid))?;
        let mut m = format!("{}: {} steps a bar", grid.name(), self.project.loop_.steps_per_bar());
        if r.moved > 0 {
            m += &format!(", {} loop steps moved to the new grid", r.moved);
        }
        if r.merged > 0 {
            m += &format!(", {} landed on another and merged", r.merged);
        }
        self.message = Some(m);
        Ok(r)
    }

    /// The step resolution, when it is one of the offered grids.
    pub fn resolution(&self) -> Option<Grid> {
        self.project.loop_.resolution()
    }

    /// Adds a pad at the end: empty, or with the WAV at `path` as its sound (the pad is named after the file). The other pads keep
    /// their keys; the new one gets the first key of the default layout that no pad has. Returns its index.
    pub fn add_pad(&mut self, path: Option<&Path>) -> Result<usize, CoreError> {
        let sound = match path {
            Some(p) => {
                let bytes = std::fs::read(p).inspect_err(|e| self.message = Some(e.to_string()))?;
                let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("Sound").to_string();
                Some((bytes, name, Origin::Disk(p.display().to_string())))
            }
            None => None,
        };
        let map = self.tracker.map().clone();
        self.edit_keeping("adding the pad", true, |s| {
            s.settings.remember_project(&s.project_id, &s.project, &map);
            let key = s.project.add_pad(sound.as_ref().map_or("", |(_, name, _)| name.as_str()))?;
            if let Some((bytes, name, origin)) = &sound {
                edit::load_sound(&mut s.project, s.store.as_mut(), key, name, bytes, Some(origin.clone()))?;
            }
            Ok(())
        })?;
        let pad = self.pad_count() - 1;
        self.rebuild_keys();
        let mut map = self.tracker.map().clone();
        if map.key_of(PadId(pad as u16)).is_none() {
            let defaults = drummachine_core::hotkeys::HotkeyMap::default_qwerty(32);
            let free = (0..32).filter_map(|p| defaults.key_of(PadId(p))).find(|k| map.pad_for(k).is_none()).map(str::to_string);
            if let Some(k) = free {
                let _ = map.bind(&k, PadId(pad as u16));
            }
        }
        self.tracker.set_map(map.clone(), &mut self.scratch);
        self.dispatch();
        self.settings.remember_project(&self.project_id, &self.project, &map);
        self.save_settings();
        let key = map.key_of(PadId(pad as u16)).map_or("no key".to_string(), str::to_uppercase);
        self.message = Some(format!("Added pad {} ({}), key {key}", pad + 1, self.pad_label(pad)));
        if let (Some(p), Some((bytes, _, _))) = (path, &sound) {
            self.offer_tempo_from(&file_name(p), bytes);
        }
        Ok(pad)
    }

    /// Adds a pad playing a starter-kit sound (`Kick`, `Snare`, dots; see `starter::stock_names`).
    pub fn add_stock_pad(&mut self, name: &str) -> Result<usize, CoreError> {
        let Some(bytes) = drummachine_core::starter::stock_wav(name) else {
            return Err(drummachine_core::CoreError::Invalid(format!("there is no stock sound {name}")));
        };
        let name = name.trim().to_string();
        let map = self.tracker.map().clone();
        self.edit_keeping("adding the pad", true, |s| {
            s.settings.remember_project(&s.project_id, &s.project, &map);
            let key = s.project.add_pad(&name)?;
            edit::load_sound(&mut s.project, s.store.as_mut(), key, &name, &bytes, Some(Origin::Disk(format!("stock:{name}"))))?;
            Ok(())
        })?;
        let pad = self.pad_count() - 1;
        self.rebuild_keys();
        let mut map = self.tracker.map().clone();
        if map.key_of(PadId(pad as u16)).is_none() {
            let defaults = drummachine_core::hotkeys::HotkeyMap::default_qwerty(32);
            let free = (0..32).filter_map(|p| defaults.key_of(PadId(p))).find(|k| map.pad_for(k).is_none()).map(str::to_string);
            if let Some(k) = free {
                let _ = map.bind(&k, PadId(pad as u16));
            }
        }
        self.tracker.set_map(map.clone(), &mut self.scratch);
        self.dispatch();
        self.settings.remember_project(&self.project_id, &self.project, &map);
        self.save_settings();
        self.message = Some(format!("Added pad {} ({name}) from the stock sounds", pad + 1));
        Ok(pad)
    }

    /// Removes pad `pad` with its loop steps and its hits in recorded passes (the passes stay on the timeline). The pads after it
    /// move up one and keep their keys. A recording in progress is dropped. Undo brings it all back.
    pub fn remove_pad(&mut self, pad: usize) -> Result<RemovedPad, CoreError> {
        let label = self.key_at(pad).map(|_| self.pad_label(pad).to_string()).unwrap_or_default();
        let map = self.tracker.map().clone();
        let r = self.edit_keeping("removing the pad", true, |s| {
            let key = key_id(s, pad)?;
            s.discard_recording();
            s.settings.remember_project(&s.project_id, &s.project, &map);
            s.project.remove_pad(key)
        })?;
        self.cancel_learn();
        self.touched.clear();
        self.mouse_pad = None;
        self.sounding.clear();
        self.rebuild_keys();
        self.save_settings();
        let mut m = format!("Removed pad {} ({label})", pad + 1);
        if r.loop_hits + r.pass_hits > 0 {
            m += &format!(" with {} loop steps and {} hits in {} passes", r.loop_hits, r.pass_hits, r.passes);
        }
        self.message = Some(m + ": Undo brings it back");
        Ok(r)
    }

    pub fn set_loop_shape(&mut self, beats: u16, subdivision: u8) -> Result<(), CoreError> {
        self.edit("the loop length change", |s| {
            s.discard_recording();
            s.project.set_loop_shape(beats, subdivision)
        })
    }

    /// Switches loop step `step` of pad `pad` on or off and returns whether it is on.
    pub fn toggle_step(&mut self, pad: usize, step: u32) -> Result<bool, CoreError> {
        self.edit("the step", |s| {
            let key = key_id(s, pad)?;
            s.project.toggle_step(key, step)
        })
    }

    pub fn step_is_on(&self, pad: usize, step: u32) -> bool {
        self.key_at(pad).is_some_and(|k| self.project.step_is_on(k, step))
    }

    pub fn rename_pad(&mut self, pad: usize, label: &str) -> Result<(), CoreError> {
        self.edit("the rename", |s| {
            let key = key_id(s, pad)?;
            edit::set_label(&mut s.project, key, label)
        })
    }

    pub fn set_trigger(&mut self, pad: usize, trigger: Trigger) -> Result<(), CoreError> {
        self.edit("the trigger change", |s| {
            let key = key_id(s, pad)?;
            edit::set_trigger(&mut s.project, key, trigger)
        })
    }

    /// Turns follow-tempo on or off for pad `pad`'s sound (see `edit::set_follow_tempo`).
    pub fn toggle_follow(&mut self, pad: usize) -> Result<(), CoreError> {
        let on = !self.pad_follows(pad);
        self.edit("follow tempo", |s| {
            let key = key_id(s, pad)?;
            edit::set_follow_tempo(&mut s.project, key, on, drummachine_core::model::StretchQuality::Good)
        })?;
        self.message = Some(if on {
            format!("Pad {} follows the tempo from {} BPM", pad + 1, self.project.tempo.bpm)
        } else {
            format!("Pad {} keeps its own length", pad + 1)
        });
        Ok(())
    }

    pub fn toggle_gate(&mut self, pad: usize) -> Result<(), CoreError> {
        let to = if self.pad_is_gate(pad) { Trigger::OneShot } else { Trigger::Gate };
        self.set_trigger(pad, to)
    }

    // ---- sounds and chains -------------------------------------------------------------------------------------------------

    /// Loads the WAV at `path` as the sound of pad `pad`.
    pub fn load_sound_file(&mut self, pad: usize, path: &Path) -> Result<(), CoreError> {
        let bytes = std::fs::read(path)?;
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("Sound").to_string();
        let origin = Origin::Disk(path.display().to_string());
        self.edit("loading the sound", |s| {
            let key = key_id(s, pad)?;
            edit::load_sound(&mut s.project, s.store.as_mut(), key, &name, &bytes, Some(origin)).map(|_| ())
        })?;
        self.message = Some(format!("Loaded {name} on pad {}", pad + 1));
        self.offer_tempo_from(&file_name(path), &bytes);
        Ok(())
    }

    pub fn clear_sound(&mut self, pad: usize) -> Result<(), CoreError> {
        self.edit("clearing the sound", |s| {
            let key = key_id(s, pad)?;
            edit::clear_sound(&mut s.project, key)
        })
    }

    /// Adds the plugin `plugin` to the end of pad `pad`'s chain.
    pub fn add_plugin(&mut self, pad: usize, plugin: &str) -> Result<usize, CoreError> {
        let r = self.edit("adding the plugin", |s| {
            let key = key_id(s, pad)?;
            edit::add_plugin(&mut s.project, &s.registry, key, plugin)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    pub fn remove_plugin(&mut self, pad: usize, index: usize) -> Result<(), CoreError> {
        let r = self.edit("removing the plugin", |s| {
            let key = key_id(s, pad)?;
            edit::remove_plugin(&mut s.project, key, index)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    pub fn move_plugin(&mut self, pad: usize, from: usize, to: usize) -> Result<(), CoreError> {
        let r = self.edit("moving the plugin", |s| {
            let key = key_id(s, pad)?;
            edit::move_plugin(&mut s.project, key, from, to)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    pub fn toggle_bypass(&mut self, pad: usize, index: usize) -> Result<bool, CoreError> {
        let r = self.edit("the bypass", |s| {
            let key = key_id(s, pad)?;
            edit::toggle_bypass(&mut s.project, key, index)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    pub fn nudge_param(&mut self, pad: usize, index: usize, name: &str, direction: i32) -> Result<Param, CoreError> {
        let r = self.edit(&history::setting(pad, index, name), |s| {
            let key = key_id(s, pad)?;
            edit::nudge_param(&mut s.project, &s.registry, key, index, name, direction)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    fn changed_plugin(&mut self, pad: usize, ok: bool) {
        if ok {
            self.plugin_changed(pad);
        }
    }

    /// Sets a setting of the plugin at `index` on pad `pad`: a typed or slid number, a switch, or a choice from its list. Values out
    /// of range, of the wrong kind or not in the list are refused. Quick changes to settings are one change for undo.
    pub fn set_param(&mut self, pad: usize, index: usize, name: &str, value: Param) -> Result<(), CoreError> {
        let r = self.edit(&history::setting(pad, index, name), |s| {
            let key = key_id(s, pad)?;
            edit::set_param(&mut s.project, &s.registry, key, index, name, value)
        });
        self.changed_plugin(pad, r.is_ok());
        r
    }

    /// The parameters of the plugin at `index` on pad `pad`, with values, for the panel.
    pub fn params_of(&self, pad: usize, index: usize) -> Result<Vec<edit::ParamView>, CoreError> {
        edit::params_of(&self.project, &self.registry, key_id(self, pad)?, index)
    }

    /// Peaks of pad `pad`'s sound for a preview (empty when the pad has no sound).
    pub fn peaks(&self, pad: usize, buckets: usize) -> Vec<f32> {
        let Some(key) = self.key_at(pad) else { return Vec::new() };
        edit::key_peaks(&self.project, self.store.as_ref(), key, buckets).ok().flatten().unwrap_or_default()
    }

    // ---- recording settings and passes -------------------------------------------------------------------------------------

    /// Turns snap on or off for recording and for re-quantising.
    pub fn set_snap(&mut self, on: bool) {
        if self.refused().is_some() {
            return;
        }
        self.checkpoint("the snap change");
        self.project.quantize.enabled = on;
        self.dirty = true;
    }

    pub fn set_grid(&mut self, grid: Grid) {
        if self.refused().is_some() {
            return;
        }
        self.checkpoint("the snap grid change");
        self.project.quantize.grid = grid;
        self.dirty = true;
    }

    /// Switches overdub and replace for the next recordings.
    pub fn toggle_record_mode(&mut self) {
        use drummachine_core::record::RecordMode::{Overdub, Replace};
        let r = &mut self.settings.record;
        r.mode = if r.mode == Overdub { Replace } else { Overdub };
        self.save_settings();
    }

    pub fn set_latency_ms(&mut self, ms: f64) {
        self.settings.record.latency_ms = ms.clamp(0.0, super::typing::MAX_LATENCY_MS);
        self.save_settings();
    }

    /// Plays the step loop, the newest pass, the song, or the arrangement.
    pub fn set_view(&mut self, view: View) -> Result<(), CoreError> {
        if view == View::Arrangement && !self.arrangement_playable() {
            let e = CoreError::Invalid("the arrangement is empty: + on a saved loop lines it up there".into());
            self.message = Some(e.to_string());
            return Err(e);
        }
        self.note_song_beat(None);
        let old = self.view;
        // picking what plays leaves a selected pass
        self.selected = None;
        self.view = view;
        if self.view != old && self.rec.is_some() {
            self.discard_recording();
        }
        self.resync().inspect_err(|e| {
            self.view = old;
            self.message = Some(e.to_string());
        })
    }

    /// Removes the newest pass (undo of a recording).
    pub fn undo_pass(&mut self) -> bool {
        if self.refused().is_some() {
            return false;
        }
        if self.project.passes.is_empty() {
            self.message = Some("No pass to undo".into());
            return false;
        }
        self.checkpoint("removing the newest pass");
        self.project.undo_last_pass();
        self.after_pass_change("Removed the newest pass");
        true
    }

    pub fn delete_pass(&mut self, id: PassId) -> bool {
        if self.refused().is_some() {
            return false;
        }
        if self.project.pass(id).is_none() {
            return false;
        }
        self.checkpoint("removing the pass");
        self.project.delete_pass(id);
        self.after_pass_change("Removed the pass");
        true
    }

    pub fn toggle_pass_muted(&mut self, id: PassId) -> bool {
        if self.refused().is_some() {
            return false;
        }
        let Some(now) = self.project.pass(id).map(|p| !p.muted) else { return false };
        self.checkpoint(if now { "muting the pass" } else { "unmuting the pass" });
        self.project.set_pass_muted(id, now);
        self.after_pass_change(if now { "Muted the pass" } else { "Unmuted the pass" });
        true
    }

    /// Re-snaps the newest pass from its raw presses under the current grid and strength.
    pub fn requantize_last_pass(&mut self) -> bool {
        if self.refused().is_some() {
            return false;
        }
        let Some(id) = self.project.last_pass().map(|p| p.id) else { return false };
        self.checkpoint("snapping the pass again");
        let moved = self.project.requantize_pass(id).unwrap_or(0);
        self.after_pass_change(&format!("Snapped again: {moved} hits moved"));
        true
    }

    /// Makes the snap of the newest pass permanent.
    pub fn commit_last_pass(&mut self) -> bool {
        if self.refused().is_some() {
            return false;
        }
        let Some(id) = self.project.last_pass().map(|p| p.id) else { return false };
        self.checkpoint("committing the pass");
        self.project.commit_pass(id);
        self.after_pass_change("The newest pass is committed");
        true
    }

    fn after_pass_change(&mut self, message: &str) {
        self.dirty = true;
        if self.project.timeline.passes.is_empty() && self.view != View::Loop {
            self.view = View::Loop;
        }
        let r = self.resync();
        if !self.note(r) {
            return;
        }
        self.message = Some(message.to_string());
    }

    /// The passes on the timeline in order, for the strip: id, start and length in beats, whether muted, and the number of hits.
    pub fn timeline_blocks(&self) -> Vec<Block> {
        let tpb = f64::from(drummachine_core::time::TICKS_PER_BEAT);
        self.project
            .timeline
            .passes
            .iter()
            .filter_map(|pl| {
                let p = self.project.pass(pl.pass)?;
                Some(Block { id: p.id, start: pl.start as f64 / tpb, beats: p.length as f64 / tpb, muted: p.muted, hits: p.hits.len() })
            })
            .collect()
    }

    /// The length of what plays, in beats (the loop, or the song).
    pub fn play_beats(&self) -> f64 {
        self.live.song_ticks() as f64 / f64::from(drummachine_core::time::TICKS_PER_BEAT)
    }

    // ---- files -------------------------------------------------------------------------------------------------------------

    /// Saves the project to the folder it has (see [`Session::save_as`]).
    pub fn save(&mut self) -> Result<(), CoreError> {
        let Some(dir) = self.folder.clone() else {
            return Err(CoreError::Invalid("the project has no folder yet: use Save as".into()));
        };
        self.save_as(&dir)
    }

    /// Saves the project as a folder (`project.json` and `audio/`) and keeps working from there.
    pub fn save_as(&mut self, dir: &Path) -> Result<(), CoreError> {
        let r = file::save(dir, &self.project, self.store.as_ref());
        if !self.note(r) {
            return Err(CoreError::Invalid(self.message.clone().unwrap_or_default()));
        }
        // From here the project lives in the folder: its pad keys move with it.
        let old_id = std::mem::replace(&mut self.project_id, dir.display().to_string());
        if old_id != self.project_id
            && let Some(keys) = self.settings.project_keys.get(&old_id).cloned()
        {
            self.settings.project_keys.insert(self.project_id.clone(), keys);
            self.save_settings();
        }
        self.folder = Some(dir.to_path_buf());
        self.dirty = false;
        self.message = Some(format!("Saved to {}", dir.display()));
        Ok(())
    }

    /// Opens the project in `dir`. The current one is replaced; nothing changes if it cannot be opened.
    pub fn open(&mut self, dir: &Path) -> Result<(), CoreError> {
        if let Some(e) = self.refused() {
            return Err(e);
        }
        let (project, store) = file::load(dir).inspect_err(|e| self.message = Some(e.to_string()))?;
        // Check it plays before letting go of the old one.
        let looped =
            drummachine_core::render::looping_scene(&project, &store, &self.registry, &self.live.spec(), &drummachine_core::render::LoopSource::Loop);
        if let Err(e) = looped {
            self.message = Some(e.to_string());
            return Err(e);
        }
        if !self.external {
            self.stop();
        }
        self.discard_recording();
        self.project = project;
        self.clear_history();
        self.store = Box::new(store);
        self.folder = Some(dir.to_path_buf());
        self.project_id = dir.display().to_string();
        self.view = View::Loop;
        self.dirty = false;
        self.sounding.clear();
        let r = self.resync();
        self.note(r);
        self.rebuild_keys();
        self.message = Some(format!("Opened {}", dir.display()));
        Ok(())
    }

    /// The project as the bytes of one project file (`.songnotes`, see [`drummachine_core::bundle`]), for a file picker to write.
    pub fn bundle(&mut self) -> Result<Vec<u8>, CoreError> {
        drummachine_core::bundle::pack(&self.project, self.store.as_ref()).inspect_err(|e| self.message = Some(e.to_string()))
    }

    /// Writes the project as one `.songnotes` file at `path` (the extension is added when missing), for a phone or another
    /// computer. The project keeps its own folder and unsaved state; this is a copy.
    pub fn save_bundle(&mut self, path: &Path) -> Result<PathBuf, CoreError> {
        let path = if drummachine_core::bundle::is_bundle(path) {
            path.to_path_buf()
        } else {
            let mut name = path.as_os_str().to_owned();
            name.push(format!(".{}", drummachine_core::bundle::EXTENSION));
            PathBuf::from(name)
        };
        let bytes = self.bundle()?;
        drummachine_core::bundle::write(&path, &bytes).inspect_err(|e| self.message = Some(e.to_string()))?;
        self.message = Some(format!("Saved a copy as {}", path.display()));
        Ok(path)
    }

    /// Opens a project file's bytes: they are checked and opened from a folder beside `dir`, which then replaces `dir` and is opened
    /// from there, so the app's own project folder holds the opened project. Nothing changes if the file cannot be read or played.
    /// `name` is what the message calls it.
    pub fn open_bundle(&mut self, bytes: &[u8], dir: &Path, name: &str) -> Result<(), CoreError> {
        if let Some(e) = self.refused() {
            return Err(e);
        }
        let staging = dir.with_extension("incoming");
        let _ = std::fs::remove_dir_all(&staging);
        let opened = drummachine_core::bundle::unpack(bytes, &staging).and_then(|_| self.open(&staging));
        if let Err(e) = opened {
            let _ = std::fs::remove_dir_all(&staging);
            self.message = Some(e.to_string());
            return Err(e);
        }
        if dir.exists() {
            std::fs::remove_dir_all(dir)?;
        }
        std::fs::rename(&staging, dir)?;
        self.open(dir)?;
        self.message = Some(format!("Opened {name}"));
        Ok(())
    }

    /// Replaces the current project with a fresh starter kit: empty passes and arrangement, default tempo and bars, no folder.
    /// Undo is not kept (the previous project is gone, as with Open). Followers receive the new project.
    pub fn new_project(&mut self) -> Result<(), CoreError> {
        if let Some(e) = self.refused() {
            return Err(e);
        }
        let mut store = drummachine_core::MemoryStore::new();
        let project = drummachine_core::starter::starter_project(&mut store)?;
        if !self.external {
            self.stop();
        }
        self.discard_recording();
        self.project = project;
        self.clear_history();
        self.store = Box::new(store);
        self.folder = None;
        self.project_id = self.project.name.clone();
        self.view = View::Loop;
        self.selected = None;
        self.pending_saved = None;
        self.dirty = false;
        self.sounding.clear();
        let r = self.resync();
        self.note(r);
        self.rebuild_keys();
        self.message = Some("Started a new project".into());
        Ok(())
    }

    /// Exports what the project plays as a WAV: the arrangement in the Arrangement view, else the song if there are passes, else the
    /// loop (with its ring-out folded onto the start so it repeats cleanly).
    pub fn export_mix(&mut self, path: &Path) -> Result<(), CoreError> {
        let backing_in = self.project.backing.as_ref().is_some_and(|b| b.export && b.sounds());
        let target = if self.view == View::Arrangement && (!self.project.arrangement.is_empty() || backing_in) {
            Target::Arrangement
        } else if self.project.timeline.passes.is_empty() {
            Target::Loop { repeats: 1 }
        } else {
            Target::Timeline
        };
        let tail = if matches!(target, Target::Loop { .. }) { Tail::Wrap } else { Tail::Keep };
        let wave =
            render(&self.project, self.store.as_ref(), &self.registry, &EXPORT, &target, tail).inspect_err(|e| self.message = Some(e.to_string()))?;
        self.write_audio(&wave, path)?;
        let backing = match self.project.backing.as_ref() {
            Some(b) if b.export && b.sounds() && matches!(target, Target::Arrangement | Target::Timeline) => ", with the backing track",
            Some(_) => ", without the backing track",
            None => "",
        };
        self.message = Some(format!("Exported {}{backing}", path.display()));
        Ok(())
    }

    /// Exports pad `pad`'s processed sound (what the pad plays, through its chain), as the format the file name asks for.
    pub fn export_pad(&mut self, pad: usize, path: &Path) -> Result<(), CoreError> {
        let key = key_id(self, pad)?;
        let wave = render(&self.project, self.store.as_ref(), &self.registry, &EXPORT, &Target::Key(key), Tail::Keep)
            .inspect_err(|e| self.message = Some(e.to_string()))?;
        self.write_audio(&wave, path)?;
        self.message = Some(format!("Exported pad {} to {}", pad + 1, path.display()));
        Ok(())
    }

    /// The format new exports start with (the file dialog's suggested name uses it).
    pub fn export_format(&self) -> ExportFormat {
        self.export_format
    }

    /// Sets the format new exports start with (WAV, FLAC, MP3 or Opus).
    pub fn set_export_format(&mut self, format: ExportFormat) {
        self.export_format = format;
        self.message = Some(format!("Exports are {} files", self.export_format.label()));
    }

    /// Moves to the next format in WAV, FLAC, MP3, Opus.
    pub fn cycle_export_format(&mut self) {
        self.export_format = self.export_format.next();
        self.message = Some(format!("Exports are {} files", self.export_format.label()));
    }

    /// Uses `exec` for FLAC, MP3 and Opus instead of looking for ffmpeg (tests, or a bundled ffmpeg).
    pub fn set_ffmpeg(&mut self, exec: Box<dyn Exec>) {
        self.ffmpeg = Some(exec);
        self.ffmpeg_looked = true;
    }

    /// Writes `wave` in the format the extension of `path` names (WAV when it names none). ffmpeg is looked for once, when a format needs it:
    /// `DRUMMACHINE_FFMPEG`, beside the program, then `PATH`.
    fn write_audio(&mut self, wave: &weirdnet_media::waveform::Waveform, path: &Path) -> Result<(), CoreError> {
        let format = ExportFormat::from_path(path).unwrap_or(ExportFormat::Wav);
        if format.needs_ffmpeg() && !self.ffmpeg_looked {
            self.ffmpeg_looked = true;
            self.ffmpeg = weirdnet_media::ffmpeg::Runner::locate(Some("DRUMMACHINE_FFMPEG")).ok().map(|r| Box::new(r) as Box<dyn Exec>);
        }
        let bytes =
            drummachine_core::export::encode(self.ffmpeg.as_deref(), wave, format, 1 << 30).inspect_err(|e| self.message = Some(e.to_string()))?;
        std::fs::write(path, bytes).inspect_err(|e| self.message = Some(e.to_string()))?;
        Ok(())
    }

    // ---- pad keys ----------------------------------------------------------------------------------------------------------

    /// Starts rebinding pad `pad`: the next key pressed becomes its key (Escape cancels).
    pub fn begin_learn(&mut self, pad: usize) {
        if pad < self.pad_count() {
            self.learn = Some(PadId(pad as u16));
            self.conflict = None;
            self.message = Some(format!("Press the key for pad {} (Escape cancels)", pad + 1));
        }
    }

    pub fn learning(&self) -> Option<usize> {
        self.learn.map(|p| usize::from(p.0))
    }

    pub fn conflict(&self) -> Option<&Conflict> {
        self.conflict.as_ref()
    }

    pub fn cancel_learn(&mut self) {
        self.learn = None;
        self.conflict = None;
    }

    pub(super) fn learn_key(&mut self, key: &str, _mods: Modifiers) {
        let Some(pad) = self.learn else { return };
        if key == "escape" {
            self.cancel_learn();
            self.message = Some("Rebinding cancelled".into());
            return;
        }
        if matches!(key, "shift" | "control" | "ctrl" | "alt" | "platform" | "cmd" | "super") {
            return; // a modifier alone is not a key to bind; wait for the real one
        }
        let mut map = self.tracker.map().clone();
        match map.bind(key, pad) {
            Ok(()) => self.apply_keys(map, pad, key),
            Err(BindError::InUse(other)) => {
                self.conflict = Some(Conflict { key: key.to_lowercase(), pad, other });
                self.learn = None;
                self.message = Some(format!("{} already plays pad {}: swap them, or take the key", key.to_uppercase(), other.0 + 1));
            }
            Err(e) => {
                self.message = Some(format!("{e}: press another key (Escape cancels)"));
            }
        }
    }

    /// Answers a [`Conflict`]: `swap` hands the pad's old key to the other pad, otherwise the other pad is left without a key.
    pub fn resolve_conflict(&mut self, swap: bool) {
        let Some(c) = self.conflict.take() else { return };
        let mut map = self.tracker.map().clone();
        if swap {
            let _ = map.bind_swapping(&c.key, c.pad);
        } else {
            map.unbind(c.other);
            let _ = map.bind(&c.key, c.pad);
        }
        self.apply_keys(map, c.pad, &c.key);
    }

    fn apply_keys(&mut self, map: drummachine_core::hotkeys::HotkeyMap, pad: PadId, key: &str) {
        self.tracker.set_map(map.clone(), &mut self.scratch);
        self.dispatch();
        self.settings.remember_project(&self.project_id, &self.project, &map);
        self.save_settings();
        self.learn = None;
        self.message = Some(format!("Pad {} plays {}", pad.0 + 1, key.to_uppercase()));
    }

    /// The height of the loop strip rows: what the user dragged it to, else enough for every pad.
    pub fn loop_strip_height(&self) -> f32 {
        crate::layout::clamp_strip_height(self.settings.loop_strip_height.unwrap_or_else(|| crate::layout::default_strip_height(self.pad_count())))
    }

    /// Follows a drag of the strip's bottom edge. Not saved until the drag ends.
    pub fn set_loop_strip_height(&mut self, h: f32) {
        self.settings.loop_strip_height = Some(crate::layout::clamp_strip_height(h));
    }

    /// Ends a drag: writes the height to the settings file.
    pub fn finish_loop_strip_resize(&mut self) {
        self.save_settings();
    }

    /// Back to showing every pad row, saved.
    pub fn reset_loop_strip_height(&mut self) {
        self.settings.loop_strip_height = None;
        self.save_settings();
        self.message = Some("Loop strip height reset".to_string());
    }

    pub fn arrangement_height(&self) -> f32 {
        crate::layout::clamp_arrangement_height(self.settings.arrangement_height.unwrap_or(crate::layout::DEFAULT_ARRANGEMENT_HEIGHT))
    }

    pub fn set_arrangement_height(&mut self, h: f32) {
        self.settings.arrangement_height = Some(crate::layout::clamp_arrangement_height(h));
    }

    pub fn finish_arrangement_resize(&mut self) {
        self.save_settings();
    }

    pub fn reset_arrangement_height(&mut self) {
        self.settings.arrangement_height = None;
        self.save_settings();
        self.message = Some("Arrangement height reset".to_string());
    }

    /// How far the arrangement (`timeline` false) or the timeline lane is zoomed in, for this project (1 is the default).
    pub fn lane_zoom(&self, timeline: bool) -> f32 {
        let z = self.settings.project_zoom.get(&self.project_id).copied().unwrap_or_default();
        if timeline { z.timeline } else { z.arrangement }
    }

    /// Sets a lane's zoom for this project (clamped to [`crate::layout::zoom_range`]) and saves it with the settings.
    pub fn set_lane_zoom(&mut self, timeline: bool, zoom: f32) {
        let (lo, hi) = crate::layout::zoom_range(timeline);
        let zoom = if zoom.is_finite() { zoom.clamp(lo, hi) } else { 1.0 };
        if (self.lane_zoom(timeline) - zoom).abs() < 1e-4 {
            return;
        }
        let z = self.settings.project_zoom.entry(self.project_id.clone()).or_default();
        if timeline {
            z.timeline = zoom;
        } else {
            z.arrangement = zoom;
        }
        self.save_settings();
    }

    pub fn loop_label_width(&self) -> f32 {
        crate::layout::clamp_label_width(self.settings.loop_label_width.unwrap_or(crate::layout::DEFAULT_LABEL_WIDTH))
    }

    pub fn set_loop_label_width(&mut self, w: f32) {
        self.settings.loop_label_width = Some(crate::layout::clamp_label_width(w));
    }

    pub fn finish_loop_label_resize(&mut self) {
        self.save_settings();
    }

    pub fn reset_loop_label_width(&mut self) {
        self.settings.loop_label_width = None;
        self.save_settings();
        self.message = Some("Pad label width reset".to_string());
    }

    /// Writes the settings file, if there is one; a failure goes to the message.
    pub(super) fn save_settings(&mut self) {
        let Some(path) = self.settings_path.clone() else { return };
        if let Err(e) = self.settings.save(&path) {
            self.message = Some(format!("Could not save settings: {e}"));
        }
    }
}

/// One pass on the timeline strip.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub id: PassId,
    pub start: f64,
    pub beats: f64,
    pub muted: bool,
    pub hits: usize,
}
