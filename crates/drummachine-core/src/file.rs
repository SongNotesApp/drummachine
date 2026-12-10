//! The project on disk: a folder holding `project.json` and the audio it uses, one WAV per content reference under `audio/`.
//!
//! The JSON is pretty-printed with a fixed field order, so the same project always writes the same bytes. The file carries a version;
//! a file from a newer app is refused with [`CoreError::TooNew`] before anything else is read. Writes go to a temporary file and are
//! renamed into place, so a crash never leaves half a project.

use crate::content::{ContentRef, ContentStore, DirStore};
use crate::error::{CoreError, invalid};
use crate::model::{PROJECT_VERSION, Project};
use std::collections::BTreeSet;
use std::path::Path;

/// The project's file name inside its folder.
pub const PROJECT_FILE: &str = "project.json";

/// The folder, inside the project folder, that holds the audio.
pub const AUDIO_DIR: &str = "audio";

/// The project as JSON text. The project is validated first, so an invalid one is never written.
pub fn to_json(project: &Project) -> Result<String, CoreError> {
    project.validate()?;
    let mut text = serde_json::to_string_pretty(project)?;
    text.push('\n');
    Ok(text)
}

/// Reads a project from JSON text: the version is checked first, then the shape, then every rule of the model.
pub fn from_json(text: &str) -> Result<Project, CoreError> {
    let value: serde_json::Value = serde_json::from_str(text)?;
    let version = value.get("version").and_then(serde_json::Value::as_u64).ok_or_else(|| invalid("the project file has no version"))?;
    if version == 0 || version > u64::from(PROJECT_VERSION) {
        return Err(CoreError::TooNew { found: u32::try_from(version).unwrap_or(u32::MAX), supported: PROJECT_VERSION });
    }
    let project: Project = serde_json::from_value(value)?;
    project.validate()?;
    Ok(project)
}

/// Every content reference the project uses, once each.
pub fn referenced_content(project: &Project) -> Vec<ContentRef> {
    let set: BTreeSet<[u8; 32]> = project.instruments.iter().map(|i| i.source.0).chain(project.backing.iter().map(|b| b.source.0)).collect();
    set.into_iter().map(ContentRef).collect()
}

/// The references the project uses that `store` does not have.
pub fn missing_content(project: &Project, store: &dyn ContentStore) -> Vec<ContentRef> {
    referenced_content(project).into_iter().filter(|r| !store.contains(r)).collect()
}

/// Saves `project` in `dir` (created if needed), copying every audio file it uses from `audio` into `dir/audio`. Nothing is written
/// when the project is invalid or some audio is missing from `audio`.
pub fn save(dir: &Path, project: &Project, audio: &dyn ContentStore) -> Result<(), CoreError> {
    let json = to_json(project)?;
    let mut own = DirStore::new(dir.join(AUDIO_DIR));
    let mut loaded = Vec::new();
    for r in referenced_content(project) {
        if !own.contains(&r) {
            loaded.push(audio.get(&r)?);
        }
    }
    std::fs::create_dir_all(dir)?;
    for bytes in &loaded {
        own.put(bytes)?;
    }
    let tmp = dir.join(format!("{PROJECT_FILE}.tmp"));
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, dir.join(PROJECT_FILE))?;
    Ok(())
}

/// Loads the project in `dir` and the store of its audio. The audio itself is read, and checked against its hash, when it is used.
pub fn load(dir: &Path) -> Result<(Project, DirStore), CoreError> {
    let text = std::fs::read_to_string(dir.join(PROJECT_FILE))?;
    let project = from_json(&text)?;
    Ok((project, DirStore::new(dir.join(AUDIO_DIR))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MemoryStore;
    use crate::model::{ChainStep, Hit, KeyId, Origin};

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dm-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample() -> (Project, MemoryStore) {
        let mut store = MemoryStore::new();
        let kick = store.put(b"RIFF-kick").unwrap();
        let snare = store.put(b"RIFF-snare").unwrap();
        let mut p = Project::new("Sunday demo");
        let a = p.add_instrument("kick", kick);
        let b = p.add_instrument("snare", snare);
        p.instruments[0].origin = Some(Origin::Disk("kick.wav".into()));
        p.instruments[1].chain.push(ChainStep::new("weirdnet.gain").float("gain_db", -3.0));
        p.keys[0].instrument = Some(a);
        p.keys[1].instrument = Some(b);
        p.keys[1].hotkey = Some("w".into());
        p.set_tempo(98.5).unwrap();
        p.toggle_step(KeyId(0), 0).unwrap();
        p.toggle_step(KeyId(1), 4).unwrap();
        p.append_pass(vec![Hit { key: KeyId(1), at: 480, raw_at: Some(475), length: Some(100) }], 4 * 960);
        (p, store)
    }

    #[test]
    fn save_then_load_returns_the_same_project_and_audio() {
        let (p, store) = sample();
        let dir = scratch("roundtrip");
        save(&dir, &p, &store).unwrap();
        let (back, audio) = load(&dir).unwrap();
        assert_eq!(back, p);
        for r in referenced_content(&p) {
            assert_eq!(audio.get(&r).unwrap(), store.get(&r).unwrap());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_same_project_always_writes_the_same_bytes() {
        let (p, _) = sample();
        let a = to_json(&p).unwrap();
        assert_eq!(a, to_json(&p.clone()).unwrap());
        assert!(a.ends_with("}\n") && a.contains("\"loop\"") && a.contains("\"version\": 1"));
        assert_eq!(from_json(&a).unwrap(), p);
    }

    #[test]
    fn a_newer_version_is_refused_before_the_shape_is_read() {
        let err = from_json(r#"{"version": 2, "something": "new"}"#).unwrap_err();
        assert!(matches!(err, CoreError::TooNew { found: 2, supported: 1 }), "{err}");
        assert!(matches!(from_json(r#"{"version": 0}"#), Err(CoreError::TooNew { .. })));
        assert!(from_json(r#"{"name": "x"}"#).is_err());
        assert!(from_json("not json").is_err());
    }

    #[test]
    fn a_file_that_breaks_a_rule_is_refused_with_the_rule() {
        let (p, _) = sample();
        let text = to_json(&p).unwrap().replace("\"bpm\": 98.5", "\"bpm\": 5.0");
        assert!(from_json(&text).unwrap_err().to_string().contains("tempo"));
    }

    #[test]
    fn saving_an_invalid_project_or_with_missing_audio_writes_nothing() {
        let (mut p, store) = sample();
        let dir = scratch("refuse");
        p.tempo.bpm = 1.0;
        assert!(save(&dir, &p, &store).is_err());
        assert!(!dir.exists());
        let (p, _) = sample();
        let err = save(&dir, &p, &MemoryStore::new()).unwrap_err();
        assert!(matches!(err, CoreError::MissingContent(_)));
        assert!(!dir.join(PROJECT_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_again_replaces_the_file_and_keeps_the_audio() {
        let (mut p, store) = sample();
        let dir = scratch("again");
        save(&dir, &p, &store).unwrap();
        p.set_tempo(140.0).unwrap();
        save(&dir, &p, &store).unwrap();
        assert_eq!(load(&dir).unwrap().0.tempo.bpm, 140.0);
        assert!(!dir.join("project.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_content_lists_what_the_store_lacks() {
        let (p, store) = sample();
        assert!(missing_content(&p, &store).is_empty());
        assert_eq!(missing_content(&p, &MemoryStore::new()).len(), 2);
    }

    #[test]
    fn a_file_from_before_the_step_resolution_loads_at_sixteen_steps_a_bar() {
        // The format always stored the loop's steps per beat; a file from the fixed-16 build is the 1/16 resolution, unchanged.
        let p = from_json(include_str!("../tests/golden/project.json")).unwrap();
        assert_eq!((p.loop_.resolution(), p.loop_.steps_per_bar()), (Some(crate::Grid::Sixteenth), 16));
        let mut fine = p.clone();
        fine.set_resolution(crate::Grid::ThirtySecond).unwrap();
        let text = to_json(&fine).unwrap();
        assert!(text.contains("\"subdivision\": 8") && text.contains("\"version\": 1"));
        assert_eq!(from_json(&text).unwrap(), fine);
    }

    #[test]
    fn loading_a_folder_with_no_project_is_an_io_error() {
        let dir = scratch("none");
        assert!(matches!(load(&dir), Err(CoreError::Io(_))));
    }
}
