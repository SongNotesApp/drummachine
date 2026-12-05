//! The backing track: a WAV that plays under the arrangement and the song, in step with their transport, to listen to while laying
//! loops out. Loading one also looks for its tempo, with the same notice as any imported WAV (`tempo_import`). It plays in the
//! Arrangement and Song views at its own speed; Play, Stop and the playhead move it with them. It has a volume, a mute, a start nudge
//! for lining its downbeat up with a bar, and a switch for putting it in an export (off until chosen). All of it is saved with the project
//! and each change is one Undo.

use super::{Session, View, number_text};
use drummachine_core::CoreError;
use drummachine_core::backing::{Backing, MAX_GAIN, MAX_OFFSET_MS};
use std::path::Path;
use std::rc::Rc;
use weirdnet_media::waveform::Waveform;

/// The backing track's undo names; quick repeats of the volume and the start merge into one change.
pub(super) const START: &str = "the backing track start change";
pub(super) const VOLUME: &str = "the backing track volume change";

/// How many buckets of the waveform are kept for drawing.
pub const PEAK_BUCKETS: usize = 4000;

#[cfg(test)]
mod tests;

/// What the window draws of the track: its length and its waveform.
#[derive(Debug, Clone, PartialEq)]
pub struct BackingInfo {
    pub secs: f64,
    /// 0 to 1 per bucket, [`PEAK_BUCKETS`] of them over the whole track.
    pub peaks: Vec<f32>,
}

impl Session {
    /// The project's backing track.
    pub fn backing(&self) -> Option<&Backing> {
        self.project.backing.as_ref()
    }

    /// Its length and waveform, read the first time and kept while the track is the same.
    pub fn backing_info(&self) -> Option<Rc<BackingInfo>> {
        let b = self.project.backing.as_ref()?;
        let mut cache = self.backing_cache.borrow_mut();
        if let Some((source, info)) = cache.as_ref()
            && *source == b.source
        {
            return Some(info.clone());
        }
        let wave = Waveform::from_wav(&self.store.get(&b.source).ok()?).ok()?;
        let info = Rc::new(BackingInfo { secs: wave.duration_secs(), peaks: drummachine_core::edit::peaks(&wave, PEAK_BUCKETS) });
        *cache = Some((b.source, info.clone()));
        Some(info)
    }

    /// How many bars the track takes from the start of the song at the current tempo, counting its start nudge (0 when none, or muted).
    pub fn backing_bars(&self) -> u32 {
        let Some(b) = self.project.backing.as_ref().filter(|b| b.sounds()) else { return 0 };
        let Some(info) = self.backing_info() else { return 0 };
        let beats = (info.secs + b.offset_ms / 1000.0).max(0.0) * self.project.tempo.bpm / 60.0;
        (beats / f64::from(drummachine_core::BEATS_PER_BAR)).ceil() as u32
    }

    /// Whether the Arrangement view has something to play: clips, or a backing track that sounds.
    pub(super) fn arrangement_playable(&self) -> bool {
        !self.project.arrangement.is_empty() || self.project.backing.as_ref().is_some_and(Backing::sounds)
    }

    fn change_backing(&mut self, what: &str, f: impl FnOnce(&mut Backing)) -> Result<(), CoreError> {
        if self.project.backing.is_none() {
            return Err(CoreError::Invalid("there is no backing track".into()));
        }
        self.edit(what, |s| {
            if let Some(b) = s.project.backing.as_mut() {
                f(b);
            }
            Ok(())
        })
    }

    /// Loads the WAV at `path` as the backing track (replacing the one there is), shows the Arrangement view so Play plays it, and
    /// looks for its tempo (see `tempo_import`: set when clear, offered when not, never stretched).
    pub fn load_backing_file(&mut self, path: &Path) -> Result<(), CoreError> {
        let bytes = std::fs::read(path).inspect_err(|e| self.message = Some(e.to_string()))?;
        Waveform::from_wav(&bytes).inspect_err(|e| self.message = Some(e.to_string()))?;
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("Backing").to_string();
        let file = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        self.edit("loading the backing track", |s| {
            let source = s.store.put(&bytes)?;
            s.project.backing = Some(Backing::new(&name, source));
            Ok(())
        })?;
        self.backing_cache.borrow_mut().take();
        let shown = self.set_view(View::Arrangement).is_ok();
        let loaded = format!(
            "Backing track {name} loaded{}",
            if shown { ": Play plays it with the arrangement" } else { " (plays in the Arrangement and Song views)" }
        );
        self.message = Some(loaded.clone());
        self.tempo_notice = None; // it was about the old track
        self.ask_tempo_from(&file, &bytes);
        // the tempo's outcome, when there is one, goes after it
        if let Some(tempo) = self.message.take_if(|m| *m != loaded) {
            self.message = Some(format!("Backing track {name} loaded. {tempo}"));
        }
        Ok(())
    }

    /// Takes the backing track out of the project.
    pub fn remove_backing(&mut self) -> Result<(), CoreError> {
        if self.project.backing.is_none() {
            return Err(CoreError::Invalid("there is no backing track".into()));
        }
        self.edit("removing the backing track", |s| {
            s.project.backing = None;
            Ok(())
        })?;
        if self.view == View::Arrangement && self.project.arrangement.is_empty() {
            let _ = self.set_view(View::Loop);
        }
        self.message = Some("Backing track removed (Undo brings it back)".into());
        Ok(())
    }

    /// Sets the backing track's volume, 0 to 2 (1 is its own level).
    pub fn set_backing_gain(&mut self, gain: f32) -> Result<(), CoreError> {
        let gain = gain.clamp(0.0, MAX_GAIN);
        self.change_backing(VOLUME, |b| b.gain = gain)
    }

    pub fn toggle_backing_mute(&mut self) -> Result<(), CoreError> {
        let muted = self.project.backing.as_ref().is_some_and(|b| b.muted);
        self.change_backing("the backing track mute", |b| b.muted = !muted)?;
        self.message = Some(if muted { "Backing track on".into() } else { "Backing track muted".to_string() });
        Ok(())
    }

    /// Sets where the track starts against the start of the song, in milliseconds (later when positive).
    pub fn set_backing_offset_ms(&mut self, ms: f64) -> Result<(), CoreError> {
        let ms = (ms.clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS) * 10.0).round() / 10.0;
        self.change_backing(START, |b| b.offset_ms = ms)?;
        self.message = Some(format!("Backing track starts {} ms {}", number_text(ms.abs()), if ms < 0.0 { "early" } else { "late" }));
        Ok(())
    }

    /// Moves the start by `ms`.
    pub fn nudge_backing_offset(&mut self, ms: f64) -> Result<(), CoreError> {
        let now = self.project.backing.as_ref().map_or(0.0, |b| b.offset_ms);
        self.set_backing_offset_ms(now + ms)
    }

    /// Chooses whether exports of the arrangement and the song mix the backing track in. It is left out unless chosen.
    pub fn set_backing_export(&mut self, on: bool) -> Result<(), CoreError> {
        self.change_backing("the backing track export choice", |b| b.export = on)?;
        self.message = Some(if on {
            "Exports of the arrangement and the song include the backing track".into()
        } else {
            "Exports leave the backing track out".to_string()
        });
        Ok(())
    }
}
