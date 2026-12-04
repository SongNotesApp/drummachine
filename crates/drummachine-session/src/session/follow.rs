//! Following someone else's live session: the project is read-only here, and the host's project and sounds replace it as they change.
//! The host side reads what to share: the project and the bytes of every sound it uses.

use super::{Session, View};
use drummachine_core::content::ContentRef;
use drummachine_core::{CoreError, Project};

impl Session {
    /// Makes the project read-only (`Some(why)`) or editable again (`None`).
    pub fn set_read_only(&mut self, why: Option<String>) {
        if why.is_some() {
            self.discard_recording();
            self.typing = None;
        }
        self.read_only = why;
    }

    /// Why the project cannot be edited here, if it cannot.
    pub fn read_only(&self) -> Option<&str> {
        self.read_only.as_deref()
    }

    /// When read-only: the error for an edit, also shown as the message.
    pub(super) fn refused(&mut self) -> Option<CoreError> {
        let why = self.read_only.as_ref()?;
        let text = format!("Read only: {why}");
        self.message = Some(text.clone());
        Some(CoreError::Invalid(text))
    }

    /// Takes a tempo that the session transport sent (a `Tempo` message): set even while following (read-only), held to the
    /// allowed range, and not an undoable change here (the host owns it; the next project it sends has it too). A recording in
    /// progress is discarded, as for any tempo change. Returns whether the tempo changed.
    pub fn transport_tempo(&mut self, bpm: f64) -> Result<bool, CoreError> {
        if !bpm.is_finite() {
            return Err(CoreError::Invalid(format!("tempo {bpm} is not a number")));
        }
        let bpm = bpm.clamp(drummachine_core::time::Tempo::MIN_BPM, drummachine_core::time::Tempo::MAX_BPM);
        if (bpm - self.project.tempo.bpm).abs() < 1e-6 {
            return Ok(false);
        }
        let before = self.project.tempo;
        self.discard_recording();
        self.project.set_tempo(bpm)?;
        if let Err(e) = self.resync() {
            self.project.tempo = before;
            let _ = self.resync();
            return Err(e);
        }
        self.message = Some(format!("Tempo {} BPM from the session", super::typing::number_text(bpm)));
        Ok(true)
    }

    /// The sounds `project` uses that this session does not have yet.
    pub fn missing_sounds(&self, project: &Project) -> Vec<ContentRef> {
        let mut v: Vec<ContentRef> = project.instruments.iter().map(|i| i.source).filter(|r| !self.store.contains(r)).collect();
        v.sort();
        v.dedup();
        v
    }

    /// The bytes of a sound, if this session has it (what a host serves to its members).
    pub fn sound(&self, r: &ContentRef) -> Option<Vec<u8>> {
        self.store.get(r).ok()
    }

    /// Keeps a sound that arrived from the host. Bytes that do not match a reference the project asks for are still stored under
    /// their own hash, which is harmless.
    pub fn put_sound(&mut self, bytes: &[u8]) -> Result<ContentRef, CoreError> {
        self.store.put(bytes)
    }

    /// Takes the host's project. Every sound it uses must be here already (see [`Session::missing_sounds`]). Playback keeps going
    /// with the new scene; the view falls back to the loop if the song lost its passes.
    pub fn follow(&mut self, project: Project) -> Result<(), CoreError> {
        let missing = self.missing_sounds(&project);
        if !missing.is_empty() {
            return Err(CoreError::Invalid(format!("waiting for {} sounds", missing.len())));
        }
        let before = std::mem::replace(&mut self.project, project);
        if (self.project.timeline.passes.is_empty() && matches!(self.view, View::Pass | View::Song))
            || (self.project.arrangement.is_empty() && self.view == View::Arrangement)
        {
            self.view = View::Loop;
        }
        if let Err(e) = self.resync() {
            self.project = before;
            let _ = self.resync();
            return Err(e);
        }
        self.clear_history();
        self.sounding.clear();
        self.rebuild_keys();
        self.dirty = false;
        Ok(())
    }
}
