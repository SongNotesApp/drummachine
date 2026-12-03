//! Record-along between two real nodes on loopback. Each side has its own transport (started at different times); A plays a burst on
//! loop frames 0 and 12 000 of a 48 000-frame, two-bar loop. B hears A's recorded take exactly on its own frames 0 and 12 000, and A's
//! live dry stream exactly one bar later (24 000 and 36 000).
use drummachine_core::content::{ContentStore, MemoryStore};
use drummachine_core::starter::starter_project;
use drummachine_live::align::Mode;
use drummachine_live::bus::{self, Render, Shared};
use drummachine_live::{Incoming, LiveNet, NetConfig, sounds_of};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_net::Keypair;
use weirdnet_songnotes::live::LiveEvent;

const RATE: u32 = 48_000;
const LOOP: u64 = 48_000;
const BAR: u64 = 24_000;
const BLOCK: usize = 480;

fn net() -> LiveNet {
    let cfg = NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false };
    let n = LiveNet::start(Keypair::generate_ed25519(), &cfg).unwrap();
    let t = Instant::now();
    while n.addrs().is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(20));
    }
    n
}

fn wait(n: &LiveNet, mut f: impl FnMut(&Incoming) -> bool) {
    let t = Instant::now();
    loop {
        if n.poll().iter().any(&mut f) {
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(15), "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// An audio thread at real pace with its own transport (`offset` frames in at the start). Returns the onsets it produced, as
/// transport positions.
fn audio_thread(mut r: Render, shared: Arc<Shared>, offset: u64, stop: Arc<AtomicBool>) -> Arc<Mutex<Vec<u64>>> {
    let onsets = Arc::new(Mutex::new(Vec::new()));
    let o = onsets.clone();
    std::thread::spawn(move || {
        let mut out = vec![0.0f32; BLOCK * 2];
        let (start, mut frames, mut prev) = (Instant::now(), 0u64, 0.0f32);
        while !stop.load(Ordering::Relaxed) {
            shared.set_transport(frames, frames + offset, true, LOOP, BAR, 7680);
            r(&mut out);
            for (i, fr) in out.chunks(2).enumerate() {
                if fr[0] > 0.5 && prev <= 0.5 {
                    o.lock().unwrap().push(frames + offset + i as u64);
                }
                prev = fr[0];
            }
            frames += BLOCK as u64;
            let due = start + Duration::from_micros(frames * 1_000_000 / u64::from(RATE));
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    });
    onsets
}

/// A's voices: a 48-frame burst at loop frames 0 and 12 000 of its own transport.
fn bursts(offset: u64) -> Render {
    let mut pos = offset;
    Box::new(move |out: &mut [f32]| {
        for fr in out.chunks_mut(2) {
            let p = pos % LOOP;
            let v = if p < 48 || (12_000..12_048).contains(&p) { 0.9 } else { 0.0 };
            fr.fill(v);
            pos += 1;
        }
    })
}

#[test]
fn a_take_lands_exactly_and_live_lands_one_bar_later() {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let sounds = sounds_of(&project).iter().map(|r| store.get(r).unwrap()).collect();
    let stop = Arc::new(AtomicBool::new(false));
    let (mut a, mut b) = (net(), net());
    let (ar, ae) = bus::wrap(bursts(5_000), RATE, 2);
    let a_shared = ae.shared.clone();
    a.set_bus(ae);
    let (br, be) = bus::wrap(Box::new(|o: &mut [f32]| o.fill(0.0)), RATE, 2);
    let b_shared = be.shared.clone();
    b.set_bus(be);
    let _a_on = audio_thread(ar, a_shared, 5_000, stop.clone());
    let b_on = audio_thread(br, b_shared, 31_337, stop.clone());

    let link = a.host("jam", &project, sounds, true).unwrap();
    b.join(&link).unwrap();
    wait(&b, |i| matches!(i, Incoming::Event(LiveEvent::Waiting)));
    a.approve(&b.me()).unwrap();
    wait(&b, |i| matches!(i, Incoming::Project(..)));
    std::thread::sleep(Duration::from_millis(600)); // a pull or two so A's roster has B's addresses

    // recorded first: A streams dry, plays a whole loop, publishes it as a take; B fetches it and plays it on its own loop
    a.dry_on().unwrap();
    std::thread::sleep(Duration::from_millis(1800));
    assert_eq!(a.publish_take().unwrap(), LOOP);
    let slot = b.play_along(&a.me(), Mode::Recorded).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    b_on.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(2100));
    let heard: Vec<u64> = b_on.lock().unwrap().iter().map(|p| p % LOOP).collect();
    println!("recorded take on B's loop: {heard:?}; {:?}", b.along());
    assert!(heard.len() >= 4, "{heard:?}");
    assert!(heard.iter().all(|p| *p == 0 || *p == 12_000), "exactly on B's frames 0 and 12 000: {heard:?}");
    b.stop_along(slot);
    std::thread::sleep(Duration::from_millis(200));

    // then live, bar-aligned with the bar delay chosen from the measured delay
    let slot = b.play_along(&a.me(), Mode::LiveBars(0)).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    b_on.lock().unwrap().clear();
    std::thread::sleep(Duration::from_millis(2100));
    let heard: Vec<u64> = b_on.lock().unwrap().iter().map(|p| p % LOOP).collect();
    let stats = b.along().into_iter().find(|s| s.0 == slot).unwrap().2;
    println!("live on B's loop: {heard:?}; {stats:?}");
    assert_eq!(stats.bars, 1);
    assert!(heard.len() >= 4, "{heard:?}");
    assert!(heard.iter().all(|p| *p == 24_000 || *p == 36_000), "one bar after A played them: {heard:?}");
    assert_eq!(stats.late, 0);
    stop.store(true, Ordering::Relaxed);
}
