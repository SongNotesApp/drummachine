//! Every part of a project survives save and open: a hand-built project with every field set, and many random ones (a seeded
//! generator, so a failure repeats) compared field for field after `file::save` and `file::load`, and after the JSON alone.

use drummachine_core::backing::Backing;
use drummachine_core::file::{self, from_json, referenced_content, to_json};
use drummachine_core::model::{ChainStep, FollowTempo, Hit, KeyId, Origin, StretchQuality, Trigger};
use drummachine_core::{Clip, ContentStore, Grid, MemoryStore, Project, SavedId, SavedLoop};

/// A small seeded generator (no extra crates).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    fn chance(&mut self) -> bool {
        self.below(2) == 0
    }
    fn unit(&mut self) -> f64 {
        self.below(1_000_001) as f64 / 1_000_000.0
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("dm-roundtrip-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A project with each part filled in at random: pads (added and removed), names, sounds, chains with every kind of setting, hot
/// keys, triggers, follow tempo, a decimal tempo, the loop's shape and steps, passes (muted or not) on the timeline, the snap
/// settings, saved loops in the bank in any order with any names, clips on the arrangement, and a backing track with its settings.
fn random_project(rng: &mut Rng, store: &mut MemoryStore) -> Project {
    let mut p = Project::new(&format!("Song {}", rng.below(1000)));
    let pads = 1 + rng.below(12) as usize;
    p.set_pad_count(pads).unwrap();
    if pads > 2 && rng.chance() {
        let k = p.keys[1].id;
        p.remove_pad(k).unwrap();
    }
    for i in 0..p.keys.len() {
        p.keys[i].label = format!("Pad {} {}", i, rng.below(99));
        if rng.chance() {
            let bytes = format!("RIFF-sound-{}", rng.next()).into_bytes();
            let r = store.put(&bytes).unwrap();
            let inst = p.add_instrument(&format!("sound {i}"), r);
            let n = p.instruments.len() - 1;
            p.instruments[n].origin = match rng.below(4) {
                0 => None,
                1 => Some(Origin::Disk(format!("/x/{i}.wav"))),
                2 => Some(Origin::Url(format!("https://example.com/{i}.wav"))),
                _ => Some(Origin::Weirdnet(format!("wn:{i}"))),
            };
            if rng.chance() {
                p.instruments[n].chain.push(ChainStep::new("weirdnet.gain").float("gain_db", -12.0 * rng.unit()));
            }
            if rng.chance() {
                p.instruments[n].follow_tempo = Some(FollowTempo {
                    reference_bpm: 60.0 + (rng.below(12_000) as f64) / 100.0,
                    quality: [StretchQuality::Fast, StretchQuality::Good, StretchQuality::Best][rng.below(3) as usize],
                });
            }
            p.keys[i].instrument = Some(inst);
        }
        if rng.chance() {
            let mut step =
                ChainStep::new("weirdnet.compressor").float("ratio", 1.0 + 7.0 * rng.unit()).flag("auto", rng.chance()).choice("mode", "rms");
            step.bypass = rng.chance();
            p.keys[i].chain.push(step);
        }
        if rng.chance() {
            p.keys[i].hotkey = Some(((b'a' + rng.below(26) as u8) as char).to_string());
        }
        p.keys[i].trigger = if rng.chance() { Trigger::Gate } else { Trigger::OneShot };
    }
    p.set_tempo(20.0 + (rng.below(38_000) as f64) / 100.0).unwrap();
    let bars = 1 + rng.below(4) as u16;
    p.set_loop_bars(bars).unwrap();
    let keys: Vec<KeyId> = p.keys.iter().map(|k| k.id).collect();
    for _ in 0..rng.below(20) {
        let k = keys[rng.below(keys.len() as u64) as usize];
        let steps = p.loop_.steps();
        let _ = p.toggle_step(k, rng.below(u64::from(steps)) as u32);
    }
    for _ in 0..rng.below(4) {
        let hits = (0..rng.below(6))
            .map(|_| {
                let at = rng.below(1920);
                Hit {
                    key: keys[rng.below(keys.len() as u64) as usize],
                    at,
                    raw_at: rng.chance().then(|| at.saturating_sub(rng.below(20))),
                    length: rng.chance().then(|| 1 + rng.below(400)),
                }
            })
            .collect();
        // a pass is as long as the loop it was recorded on: whole beats, or (since 2026-12-10) any run of steps
        let length = if rng.chance() { 4 * 960 } else { 1920 + 60 * (1 + rng.below(32)) };
        let id = p.append_pass(hits, length);
        if rng.chance() {
            p.set_pass_muted(id, true);
        }
    }
    p.quantize.enabled = rng.chance();
    p.quantize.grid = Grid::ALL[rng.below(Grid::ALL.len() as u64) as usize];
    p.quantize.strength = rng.below(101) as f32 / 100.0;
    p.quantize.snap_length = rng.chance();
    let saved = rng.below(5) as u32;
    // ids out of order, as after a reorder of the bank
    let mut ids: Vec<u32> = (1..=saved).collect();
    ids.reverse();
    for id in ids {
        // whole beats as before 2026-12-10, or any run of 1/64 steps
        let length = if rng.chance() { 960 * 4 * (1 + rng.below(2)) } else { 60 * (1 + rng.below(256)) };
        p.bank.push(SavedLoop {
            id: SavedId(id),
            name: format!("loop {id} \u{e9}"),
            length,
            subdivision: 16,
            hits: vec![Hit::new(keys[0], rng.below(length))],
        });
    }
    if saved > 0 {
        for _ in 0..rng.below(8) {
            p.arrangement.clips.push(Clip::on_bar(SavedId(1 + rng.below(u64::from(saved)) as u32), rng.below(40) as u16));
        }
    }
    if rng.chance() {
        let r = store.put(format!("RIFF-backing-{}", rng.next()).as_bytes()).unwrap();
        let mut b = Backing::new("Jam", r);
        b.offset_ms = (rng.below(2001) as f64 - 1000.0) / 10.0;
        b.gain = rng.below(201) as f32 / 100.0;
        b.muted = rng.chance();
        b.export = rng.chance();
        p.backing = Some(b);
    }
    for range in [&mut p.arrangement_loop, &mut p.timeline_loop] {
        if rng.chance() {
            let start = rng.below(32) as u32;
            *range = drummachine_core::model::LoopRange {
                start: u64::from(start) * 960 + 240 * rng.below(4),
                end: u64::from(start + 1 + rng.below(16) as u32) * 960,
                on: rng.chance(),
            };
        }
    }
    p.validate().unwrap_or_else(|e| panic!("the generator made an invalid project: {e}"));
    p
}

fn assert_round_trip(p: &Project, store: &MemoryStore, dir: &std::path::Path) {
    assert_eq!(&from_json(&to_json(p).unwrap()).unwrap(), p, "through JSON");
    file::save(dir, p, store).unwrap();
    let (back, audio) = file::load(dir).unwrap();
    assert_eq!(&back, p, "through save and open");
    for r in referenced_content(p) {
        assert_eq!(audio.get(&r).unwrap(), store.get(&r).unwrap(), "audio {r:?}");
    }
    // saving what was opened writes the same bytes
    assert_eq!(to_json(&back).unwrap(), to_json(p).unwrap());
}

#[test]
fn random_projects_come_back_whole() {
    let mut rng = Rng(0x005e_edd2);
    for n in 0..300 {
        let mut store = MemoryStore::new();
        let p = random_project(&mut rng, &mut store);
        let dir = scratch(&format!("random-{n}"));
        assert_round_trip(&p, &store, &dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_project_with_every_part_set_comes_back_whole() {
    let mut rng = Rng(7);
    // keep drawing until one has every optional part, so the test does not depend on luck
    let (p, store) = loop {
        let mut s = MemoryStore::new();
        let p = random_project(&mut rng, &mut s);
        let full = p.backing.is_some()
            && !p.arrangement.is_empty()
            && p.bank.len() > 1
            && !p.timeline.passes.is_empty()
            && p.passes.iter().any(|x| x.muted)
            && p.instruments.iter().any(|i| i.follow_tempo.is_some() && i.origin.is_some() && !i.chain.is_empty())
            && p.keys.iter().any(|k| k.hotkey.is_some() && k.trigger == Trigger::Gate && !k.chain.is_empty())
            && !p.arrangement_loop.is_unset()
            && !p.timeline_loop.is_unset()
            && p.tempo.bpm.fract() != 0.0;
        if full {
            break (p, s);
        }
    };
    let dir = scratch("full");
    assert_round_trip(&p, &store, &dir);
    let text = to_json(&p).unwrap();
    for part in [
        "\"arrangement\"",
        "\"arrangement_loop\"",
        "\"timeline_loop\"",
        "\"bank\"",
        "\"backing\"",
        "\"timeline\"",
        "\"passes\"",
        "\"follow_tempo\"",
        "\"hotkey\"",
        "\"Gate\"",
    ] {
        assert!(text.contains(part), "{part} is written");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_from_before_the_backing_track_still_opens() {
    // the shape 1.0.1 wrote: no "backing" key, an arrangement over a reordered bank
    let mut store = MemoryStore::new();
    let mut p = random_project(&mut Rng(99), &mut store);
    p.backing = None;
    p.bank = vec![
        SavedLoop { id: SavedId(2), name: "into 1".into(), length: 4 * 960, subdivision: 4, hits: vec![] },
        SavedLoop { id: SavedId(1), name: "intro 2".into(), length: 8 * 960, subdivision: 4, hits: vec![] },
    ];
    p.arrangement.clips = vec![Clip::on_bar(SavedId(2), 9), Clip::on_bar(SavedId(1), 0)];
    let text = to_json(&p).unwrap();
    assert!(!text.contains("backing"));
    let back = from_json(&text).unwrap();
    assert_eq!(back.arrangement.clips, p.arrangement.clips);
    assert_eq!(back, p);
}
