//! A project as one file: a zip holding the same `project.json` and `audio/` a project folder holds. Phones save and open these
//! through the system file picker, which hands out files, not folders.
//!
//! Reading checks everything before writing anything: the project must pass every rule and each audio file it uses must be in the
//! bundle and hash to its reference. Other entries are ignored, so no name from the zip ever becomes a path.

use crate::content::{ContentStore, DirStore};
use crate::error::{CoreError, invalid};
use crate::file::{self, AUDIO_DIR, PROJECT_FILE};
use crate::model::Project;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;

/// The file extension of a project bundle.
pub const EXTENSION: &str = "songnotes";

/// Bundles over this size are refused before they are read (a long backing track is far under it).
const MAX_ENTRY: u64 = 1 << 30;

fn zip_error(e: zip::result::ZipError) -> CoreError {
    invalid(format!("not a SongNotes project file ({e})"))
}

/// The project and the audio it uses, as the bytes of a bundle. Nothing is returned when the project is invalid or audio is missing.
pub fn pack(project: &Project, audio: &dyn ContentStore) -> Result<Vec<u8>, CoreError> {
    let json = file::to_json(project)?;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let text = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(PROJECT_FILE, text).map_err(zip_error)?;
    zip.write_all(json.as_bytes())?;
    // WAVs barely shrink; storing them keeps saving quick on a phone.
    let wav = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(false);
    for r in file::referenced_content(project) {
        let bytes = audio.get(&r)?;
        zip.start_file(format!("{AUDIO_DIR}/{}.wav", r.to_hex()), wav).map_err(zip_error)?;
        zip.write_all(&bytes)?;
    }
    Ok(zip.finish().map_err(zip_error)?.into_inner())
}

/// Reads a bundle into the project folder `dir` (created if needed; its `project.json` is replaced). Nothing is written unless the
/// whole bundle checks out.
pub fn unpack(bytes: &[u8], dir: &Path) -> Result<Project, CoreError> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(zip_error)?;
    let read = |zip: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str| -> Result<Vec<u8>, CoreError> {
        let entry = zip.by_name(name).map_err(|_| invalid(format!("the project file has no {name}")))?;
        if entry.size() > MAX_ENTRY {
            return Err(invalid(format!("{name} in the project file is too large")));
        }
        let mut out = Vec::new();
        entry.take(MAX_ENTRY).read_to_end(&mut out)?;
        Ok(out)
    };
    let text = String::from_utf8(read(&mut zip, PROJECT_FILE)?).map_err(|_| invalid("the project file's project.json is not text"))?;
    let project = file::from_json(&text)?;
    let mut audio = Vec::new();
    for r in file::referenced_content(&project) {
        let wav = read(&mut zip, &format!("{AUDIO_DIR}/{}.wav", r.to_hex()))?;
        if crate::ContentRef::of(&wav) != r {
            return Err(CoreError::CorruptContent(r.to_hex()));
        }
        audio.push(wav);
    }
    let mut own = DirStore::new(dir.join(AUDIO_DIR));
    std::fs::create_dir_all(dir)?;
    for wav in &audio {
        own.put(wav)?;
    }
    let tmp = dir.join(format!("{PROJECT_FILE}.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, dir.join(PROJECT_FILE))?;
    Ok(project)
}

/// Whether `path` names a project bundle (by its extension, in any case).
pub fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// The project folder a bundle opens into on a desktop: a folder named after the file, beside it (`Beat.songnotes` opens into
/// `Beat/`), or `Beat 2/`, `Beat 3/` ... when that name is taken, so nothing already there is touched.
pub fn folder_beside(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("."));
    let stem = file.file_stem().map_or_else(|| "project".to_string(), |s| s.to_string_lossy().into_owned());
    let first = parent.join(&stem);
    if !first.exists() {
        return first;
    }
    (2..).map(|n| parent.join(format!("{stem} {n}"))).find(|p| !p.exists()).expect("some numbered name is free")
}

/// Writes the bundle `bytes` to `path` through a temporary file beside it, so a failed write never leaves half a file.
pub fn write(path: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    let tmp = path.with_extension(format!("{EXTENSION}.tmp"));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::MemoryStore;
    use crate::model::KeyId;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dm-bundle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn sample() -> (Project, MemoryStore) {
        let mut store = MemoryStore::new();
        let kick = store.put(b"RIFF-kick").unwrap();
        let snare = store.put(b"RIFF-snare").unwrap();
        let mut p = Project::new("Bundle demo");
        let a = p.add_instrument("kick", kick);
        let b = p.add_instrument("snare", snare);
        p.keys[0].instrument = Some(a);
        p.keys[1].instrument = Some(b);
        p.set_tempo(123.25).unwrap();
        p.toggle_step(KeyId(0), 0).unwrap();
        (p, store)
    }

    #[test]
    fn pack_then_unpack_gives_back_the_project_and_its_audio() {
        let (p, store) = sample();
        let bytes = pack(&p, &store).unwrap();
        let dir = scratch("roundtrip");
        assert_eq!(unpack(&bytes, &dir).unwrap(), p);
        let (back, audio) = file::load(&dir).unwrap();
        assert_eq!(back, p);
        for r in file::referenced_content(&p) {
            assert_eq!(audio.get(&r).unwrap(), store.get(&r).unwrap());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bundle_with_missing_or_changed_audio_writes_nothing() {
        let (p, store) = sample();
        let mut thin = MemoryStore::new();
        thin.put(b"RIFF-kick").unwrap();
        assert!(matches!(pack(&p, &thin), Err(CoreError::MissingContent(_))));
        // Swap the snare's bytes for others of the same length.
        let bytes = pack(&p, &store).unwrap();
        let at = bytes.windows(10).position(|w| w == b"RIFF-snare").unwrap();
        let mut bad = bytes.clone();
        bad[at..at + 10].copy_from_slice(b"RIFF-snarf");
        let dir = scratch("bad");
        assert!(unpack(&bad, &dir).is_err());
        assert!(!dir.exists());
    }

    #[test]
    fn a_bundle_opens_into_a_free_folder_named_after_it() {
        let dir = scratch("beside");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Beat.SongNotes");
        assert!(is_bundle(&file) && !is_bundle(&dir.join("project.json")));
        assert_eq!(folder_beside(&file), dir.join("Beat"));
        std::fs::create_dir_all(dir.join("Beat")).unwrap();
        std::fs::create_dir_all(dir.join("Beat 2")).unwrap();
        assert_eq!(folder_beside(&file), dir.join("Beat 3"));
        write(&file, b"bytes").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"bytes");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3, "no temporary file left");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn something_else_is_refused() {
        let dir = scratch("junk");
        assert!(unpack(b"not a zip", &dir).unwrap_err().to_string().contains("not a SongNotes project file"));
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("readme.txt", SimpleFileOptions::default()).unwrap();
        zip.write_all(b"hi").unwrap();
        let other = zip.finish().unwrap().into_inner();
        assert!(unpack(&other, &dir).unwrap_err().to_string().contains("no project.json"));
        assert!(!dir.exists());
    }
}
