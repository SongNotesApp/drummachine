//! The P2 test: a project file renders to a golden WAV that is byte-stable across runs, and survives a save and load.
//!
//! The golden files are in `tests/golden/`. To write them again after a deliberate change, run with `UPDATE_GOLDEN=1`.

mod common;

use drummachine_core::file;
use drummachine_core::render::{RenderSpec, Tail, Target, render};
use drummachine_core::{ContentStore, MemoryStore};
use std::path::PathBuf;
use weirdnet_audio_plugin::Registry;
use weirdnet_media::pcm::decode_wav;
use weirdnet_media::waveform::WavFormat;

fn golden(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(name)
}

fn check(name: &str, bytes: &[u8]) {
    let path = golden(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, bytes).unwrap();
        return;
    }
    let want = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e} (run with UPDATE_GOLDEN=1 to create it)", path.display()));
    assert!(
        want == bytes,
        "{name} differs from its golden file ({} bytes against {}); run with UPDATE_GOLDEN=1 if that is intended",
        bytes.len(),
        want.len()
    );
}

fn render_timeline(project: &drummachine_core::Project, store: &dyn ContentStore) -> Vec<u8> {
    let wave = render(project, store, &Registry::with_builtins(), &RenderSpec::new(common::RATE, 1), &Target::Timeline, Tail::Keep).unwrap();
    wave.to_wav(WavFormat::Pcm16)
}

#[test]
fn the_demo_project_renders_to_the_golden_wav() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let wav = render_timeline(&project, &store);
    check("timeline.wav", &wav);
    let pcm = decode_wav(&wav).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels), (common::RATE, 1));
    assert_eq!(pcm.samples.len(), 32_000, "two passes of one second");
    assert!(pcm.samples.iter().any(|s| s.abs() > 1000), "it is not silence");
}

#[test]
fn rendering_twice_gives_the_same_bytes() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    assert!(render_timeline(&project, &store) == render_timeline(&project, &store));
}

#[test]
fn the_project_file_is_the_golden_json() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    check("project.json", file::to_json(&project).unwrap().as_bytes());
}

#[test]
fn a_saved_and_loaded_project_renders_the_same_golden_wav() {
    let mut store = MemoryStore::new();
    let project = common::demo_project(&mut store);
    let dir = std::env::temp_dir().join(format!("dm-golden-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    file::save(&dir, &project, &store).unwrap();
    let (loaded, audio) = file::load(&dir).unwrap();
    assert_eq!(loaded, project);
    let wav = render_timeline(&loaded, &audio);
    let _ = std::fs::remove_dir_all(&dir);
    check("timeline.wav", &wav);
}
