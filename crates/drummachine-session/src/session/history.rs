//! Undo. Every change this session makes to the project leaves the project as it was behind, newest last; undo puts the newest one
//! back. Adding or removing a pad also keeps the pad keys filed for the project, because those follow the pads. A rebind on its own is
//! not a project change and is not undone (it is not lost by undoing something else either). Opening or following a project starts
//! the history again.

use super::{Session, View};
use drummachine_core::Project;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// The most changes kept for undo.
pub const MAX_UNDO: usize = 100;

/// Repeats of one nudge (the tempo, one plugin setting: nudged, typed or slid) this close together are one change for undo.
const MERGE: Duration = Duration::from_millis(1500);

/// Changes whose quick repeats merge.
pub(super) const TEMPO: &str = "the tempo change";
/// Changes to one setting of one plugin are named `setting(...)`, and only repeats of that one merge.
pub(super) const SETTING: &str = "setting change";

/// The undo name of a change to setting `name` of the plugin at `index` on pad `pad`.
pub(super) fn setting(pad: usize, index: usize, name: &str) -> String {
    format!("the {name} {SETTING} (pad {}, plugin {})", pad + 1, index + 1)
}

pub(super) struct Snapshot {
    what: String,
    project: Project,
    /// The pad keys filed for the project before the change, when the change moved them (`Some(None)`: there were none).
    keys: Option<Option<BTreeMap<u32, String>>>,
    at: Instant,
}

impl Session {
    /// The pad keys filed for this project now, to keep with a change that moves them.
    pub(super) fn filed_keys(&self) -> Option<BTreeMap<u32, String>> {
        self.settings.project_keys.get(&self.project_id).cloned()
    }

    /// Keeps `before`, the project as it was before the change `what`, for undo.
    pub(super) fn remember(&mut self, what: &str, before: Project, keys: Option<Option<BTreeMap<u32, String>>>) {
        let now = Instant::now();
        if let Some(top) = self.history.last_mut()
            && (what == TEMPO || what.contains(SETTING) || what == super::backing::START || what == super::backing::VOLUME)
            && top.what == what
            && top.keys.is_none()
            && now.duration_since(top.at) < MERGE
        {
            top.at = now; // the oldest state of the run of nudges stays
            return;
        }
        self.history.push(Snapshot { what: what.to_string(), project: before, keys, at: now });
        if self.history.len() > MAX_UNDO {
            self.history.remove(0);
        }
    }

    /// Keeps the project as it is now, before a change made outside [`Session::edit`].
    pub(super) fn checkpoint(&mut self, what: &str) {
        let before = self.project.clone();
        self.remember(what, before, None);
    }

    /// Forgets every change: the project was replaced. Its tempo notice goes too.
    pub(super) fn clear_history(&mut self) {
        self.history.clear();
        self.tempo_notice = None;
    }

    /// What undo would take back, if anything.
    pub fn undo_label(&self) -> Option<&str> {
        self.history.last().map(|s| s.what.as_str())
    }

    /// How many changes undo can take back.
    pub fn undo_depth(&self) -> usize {
        self.history.len()
    }

    /// Takes back the newest change: a step, a sound, a pad added or removed, the steps per bar, a recorded pass, and so on. A
    /// recording in progress is dropped first. Returns whether anything changed.
    pub fn undo(&mut self) -> bool {
        if self.refused().is_some() {
            return false;
        }
        let Some(snap) = self.history.pop() else {
            self.message = Some("Nothing to undo".into());
            return false;
        };
        self.discard_recording();
        let now = std::mem::replace(&mut self.project, snap.project);
        if (self.project.timeline.passes.is_empty() && matches!(self.view, View::Pass | View::Song))
            || (!self.arrangement_playable() && self.view == View::Arrangement)
        {
            self.view = View::Loop;
        }
        if let Err(e) = self.resync() {
            self.project = now;
            let _ = self.resync();
            self.message = Some(e.to_string());
            return false;
        }
        if let Some(keys) = snap.keys {
            match keys {
                Some(k) => self.settings.project_keys.insert(self.project_id.clone(), k),
                None => self.settings.project_keys.remove(&self.project_id),
            };
            self.save_settings();
        }
        self.cancel_learn();
        self.sounding.clear();
        self.touched.clear();
        self.mouse_pad = None;
        self.rebuild_keys();
        self.dirty = true;
        self.message = Some(format!("Undid {}", snap.what));
        true
    }
}
