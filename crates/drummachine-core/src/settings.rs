//! This user's settings on this machine: pad keys, and how recording behaves. Never part of a project or of shared session state, so
//! collaborators cannot overwrite each other's keys.
//!
//! Pad keys resolve in layers, later ones winning: the built-in layout for the number of pads, then the profile's own default layout (by
//! pad number), then this user's bindings for this project (by key id, so they follow a pad that moves). A project made by someone else
//! may suggest keys (`PatternKey::hotkey`); they are only offered through [`Settings::suggested`], never applied.

use crate::error::CoreError;
use crate::hotkeys::{HotkeyMap, PadId};
use crate::model::{KeyId, Project};
use crate::record::RecordMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The current settings file version. A newer file is refused rather than guessed at.
pub const SETTINGS_VERSION: u32 = 1;

/// How recording behaves for this user.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RecordSettings {
    /// Overdub (default) adds hits; replace clears the pressed keys' hits.
    #[serde(with = "mode_name")]
    pub mode: RecordMode,
    /// How long a key press takes to be heard (the keyboard, the app and the audio device), in milliseconds. A recorded press is
    /// moved earlier by this much before it snaps. The default is 0 because the app cannot read the device's output latency; a user
    /// who hears recorded hits late raises it.
    pub latency_ms: f64,
}

impl Default for RecordSettings {
    fn default() -> Self {
        RecordSettings { mode: RecordMode::Overdub, latency_ms: 0.0 }
    }
}

mod mode_name {
    use super::RecordMode;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(m: &RecordMode, s: S) -> Result<S::Ok, S::Error> {
        match m {
            RecordMode::Overdub => "overdub",
            RecordMode::Replace => "replace",
        }
        .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<RecordMode, D::Error> {
        match String::deserialize(d)?.as_str() {
            "overdub" => Ok(RecordMode::Overdub),
            "replace" => Ok(RecordMode::Replace),
            other => Err(serde::de::Error::custom(format!("record mode {other:?} is not overdub or replace"))),
        }
    }
}

/// One user's settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub version: u32,
    /// The profile's default keys by pad number (from 0).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub profile_keys: BTreeMap<u16, String>,
    /// This user's keys for a project, by whatever name the app files it under (its folder), then by key id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_keys: BTreeMap<String, BTreeMap<u32, String>>,
    #[serde(default)]
    pub record: RecordSettings,
    /// The height in pixels the user dragged the loop strip to; none means "show every pad row".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_strip_height: Option<f32>,
    /// The height in pixels the user dragged the arrangement lane to; none means the default (34 px).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arrangement_height: Option<f32>,
    /// The width in pixels of the loop strip pad-label column; none means the default (84 px).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_label_width: Option<f32>,
    /// How far in the arrangement and timeline lanes are zoomed, for each project (filed like `project_keys`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub project_zoom: BTreeMap<String, LaneZoom>,
}

/// A project's lane zoom: 1 is the default (the arrangement's 48 px a bar; the timeline fitted to the window).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LaneZoom {
    #[serde(default = "one")]
    pub arrangement: f32,
    #[serde(default = "one")]
    pub timeline: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for LaneZoom {
    fn default() -> Self {
        LaneZoom { arrangement: 1.0, timeline: 1.0 }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: SETTINGS_VERSION,
            profile_keys: BTreeMap::new(),
            project_keys: BTreeMap::new(),
            record: RecordSettings::default(),
            loop_strip_height: None,
            arrangement_height: None,
            loop_label_width: None,
            project_zoom: BTreeMap::new(),
        }
    }
}

/// Gives `key` to `pad` and takes it from whoever had it. A reserved key is skipped.
fn overlay(map: &mut HotkeyMap, key: &str, pad: PadId) {
    let key = key.trim().to_lowercase();
    if let Some(other) = map.pad_for(&key)
        && other != pad
    {
        map.unbind(other);
    }
    let previous = map.key_of(pad).map(str::to_string);
    if map.bind(&key, pad).is_err()
        && let Some(previous) = previous
    {
        let _ = map.bind(&previous, pad);
    }
}

impl Settings {
    /// The keys for `project`, filed under `project_id`: the built-in layout, then the profile layout, then this user's own bindings.
    pub fn map_for(&self, project_id: &str, project: &Project) -> HotkeyMap {
        let pads = project.keys.len() as u16;
        let mut map = HotkeyMap::default_qwerty(pads);
        for (pad, key) in &self.profile_keys {
            if *pad < pads {
                overlay(&mut map, key, PadId(*pad));
            }
        }
        if let Some(mine) = self.project_keys.get(project_id) {
            for (id, key) in mine {
                if let Some(pad) = project.keys.iter().position(|k| k.id == KeyId(*id)) {
                    overlay(&mut map, key, PadId(pad as u16));
                }
            }
        }
        map
    }

    /// Remembers `map` as this user's keys for `project`.
    pub fn remember_project(&mut self, project_id: &str, project: &Project, map: &HotkeyMap) {
        let mine = map.bindings().filter_map(|(key, pad)| project.keys.get(usize::from(pad.0)).map(|k| (k.id.0, key.to_string()))).collect();
        self.project_keys.insert(project_id.to_string(), mine);
    }

    /// Remembers `map` as the profile's default layout, for projects with no keys of their own yet.
    pub fn remember_profile(&mut self, map: &HotkeyMap) {
        self.profile_keys = map.bindings().map(|(key, pad)| (pad.0, key.to_string())).collect();
    }

    /// The author's suggested key for each pad that has one, as `(pad, key)`.
    pub fn suggested(project: &Project) -> Vec<(PadId, String)> {
        project.keys.iter().enumerate().filter_map(|(i, k)| k.hotkey.clone().map(|h| (PadId(i as u16), h))).collect()
    }

    pub fn to_json(&self) -> Result<String, CoreError> {
        Ok(serde_json::to_string_pretty(self)? + "\n")
    }

    /// Reads settings. A file from a newer version is refused before its shape is read.
    pub fn from_json(text: &str) -> Result<Settings, CoreError> {
        #[derive(Deserialize)]
        struct Head {
            version: u32,
        }
        let head: Head = serde_json::from_str(text)?;
        if head.version == 0 || head.version > SETTINGS_VERSION {
            return Err(CoreError::TooNew { found: head.version, supported: SETTINGS_VERSION });
        }
        Ok(serde_json::from_str(text)?)
    }

    /// Reads the settings file at `path`; a missing file is the defaults.
    pub fn load(path: &Path) -> Result<Settings, CoreError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Settings::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(e.into()),
        }
    }

    /// Writes the settings file at `path`, through a temporary file so an interrupted write leaves the old one.
    pub fn save(&self, path: &Path) -> Result<(), CoreError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()?)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(pads: usize) -> Project {
        let mut p = Project::new("p");
        p.set_pad_count(pads).unwrap();
        p
    }

    #[test]
    fn with_nothing_saved_the_built_in_layout_applies() {
        let map = Settings::default().map_for("a", &project(8));
        assert_eq!(map, HotkeyMap::default_qwerty(8));
    }

    #[test]
    fn the_profile_layer_overrides_the_built_in_and_the_project_layer_overrides_both() {
        let p = project(8);
        let mut s = Settings::default();
        s.profile_keys.insert(0, "q".into());
        let map = s.map_for("a", &p);
        assert_eq!(map.key_of(PadId(0)), Some("q"));
        assert_eq!(map.pad_for("q"), Some(PadId(0)));
        assert_eq!(map.pad_for("z"), None, "the old key of the pad is gone");
        assert_eq!(map.pad_for("a").map(|p| p.0), Some(4));
        s.project_keys.entry("a".into()).or_default().insert(p.keys[0].id.0, "m".into());
        assert_eq!(s.map_for("a", &p).key_of(PadId(0)), Some("m"));
        assert_eq!(s.map_for("b", &p).key_of(PadId(0)), Some("q"), "another project does not see it");
    }

    #[test]
    fn a_key_taken_from_another_pad_leaves_that_pad_unbound() {
        let p = project(8);
        let mut s = Settings::default();
        s.profile_keys.insert(1, "z".into()); // z was pad 0's
        let map = s.map_for("a", &p);
        assert_eq!(map.pad_for("z"), Some(PadId(1)));
        assert_eq!(map.key_of(PadId(0)), None);
    }

    #[test]
    fn a_reserved_key_in_the_file_is_ignored_and_the_pad_keeps_its_key() {
        let p = project(4);
        let mut s = Settings::default();
        s.profile_keys.insert(0, "space".into());
        s.profile_keys.insert(1, "escape".into());
        let map = s.map_for("a", &p);
        assert_eq!(map.key_of(PadId(0)), Some("z"));
        assert_eq!(map.key_of(PadId(1)), Some("x"));
    }

    #[test]
    fn project_bindings_follow_the_key_id_not_the_position() {
        let mut p = project(4);
        let mut s = Settings::default();
        let mut map = HotkeyMap::default_qwerty(4);
        map.bind("m", PadId(0)).unwrap();
        s.remember_project("a", &p, &map);
        // The first pad moves to the end of the list: its key goes with it.
        let first = p.keys.remove(0);
        p.keys.push(first);
        let resolved = s.map_for("a", &p);
        assert_eq!(resolved.key_of(PadId(3)), Some("m"));
    }

    #[test]
    fn the_file_round_trips_and_a_missing_file_is_the_defaults() {
        let dir = std::env::temp_dir().join(format!("dm-settings-{}", std::process::id()));
        let path = dir.join("nested").join("settings.json");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.profile_keys.insert(2, "k".into());
        s.record = RecordSettings { mode: RecordMode::Replace, latency_ms: 12.5 };
        s.project_keys.entry("x".into()).or_default().insert(7, "p".into());
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), s);
        assert!(!path.with_extension("json.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_newer_file_or_a_bad_mode_is_refused() {
        assert!(matches!(Settings::from_json("{\"version\": 99, \"junk\": true}"), Err(CoreError::TooNew { found: 99, .. })));
        assert!(Settings::from_json("{\"version\": 1, \"record\": {\"mode\": \"wild\", \"latency_ms\": 0}}").is_err());
        assert!(Settings::from_json("not json").is_err());
    }

    #[test]
    fn suggestions_come_from_the_project_and_are_not_applied() {
        let mut p = project(4);
        p.keys[2].hotkey = Some("k".into());
        assert_eq!(Settings::suggested(&p), vec![(PadId(2), "k".to_string())]);
        assert_eq!(Settings::default().map_for("a", &p).key_of(PadId(2)), Some("c"));
    }
}
