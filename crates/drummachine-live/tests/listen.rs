//! Listen-along on loopback: the host streams a tone from its (simulated) audio thread, members hear it, a member that never reads
//! does not stall the others, a stranger is refused, and the take plays from a position.
use drummachine_core::content::{ContentStore, MemoryStore};
use drummachine_core::starter::starter_project;
use drummachine_live::bus::{self, Render};
use drummachine_live::listen::{MASTER, TAKE};
use drummachine_live::{Incoming, LiveNet, NetConfig, sounds_of};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_audio_stream::net::Subscriber;
use weirdnet_audio_stream::{Start, StreamError, StreamEvent, StreamId, SubscribeOptions};
use weirdnet_net::Keypair;
use weirdnet_songnotes::live::LiveEvent;

const RATE: u32 = 48_000;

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

/// An audio thread: renders 10 ms blocks at real pace; keeps the peak of what it produced.
fn audio_thread(mut r: Render, stop: Arc<AtomicBool>) -> Arc<Mutex<f32>> {
    let peak = Arc::new(Mutex::new(0.0f32));
    let p = peak.clone();
    std::thread::spawn(move || {
        let mut out = vec![0.0f32; 480 * 2];
        let start = Instant::now();
        let mut blocks = 0u32;
        while !stop.load(Ordering::Relaxed) {
            r(&mut out);
            let m = out.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            let mut g = p.lock().unwrap();
            *g = g.max(m);
            drop(g);
            blocks += 1;
            let due = start + Duration::from_millis(10 * blocks as u64);
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    });
    peak
}

fn tone() -> Render {
    let mut phase = 0.0f32;
    Box::new(move |out: &mut [f32]| {
        for fr in out.chunks_mut(2) {
            let v = (phase * std::f32::consts::TAU).sin() * 0.5;
            phase = (phase + 440.0 / RATE as f32).fract();
            fr.fill(v);
        }
    })
}

fn member(h: &LiveNet, link: &str) -> LiveNet {
    let m = net();
    m.join(link).unwrap();
    wait(&m, |i| matches!(i, Incoming::Event(LiveEvent::Waiting)));
    h.approve(&m.me()).unwrap();
    wait(&m, |i| matches!(i, Incoming::Project(..)));
    m
}

#[test]
fn members_hear_the_host_and_a_stalled_one_does_not_hold_them_up() {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let mut h = net();
    let (hr, he) = bus::wrap(tone(), RATE, 2);
    h.set_bus(he);
    let sounds = sounds_of(&project).iter().map(|r| store.get(r).unwrap()).collect();
    let link = h.host("jam", &project, sounds, true).unwrap();
    let mut a = member(&h, &link);
    let b = member(&h, &link);
    let (ar, ae) = bus::wrap(Box::new(|o: &mut [f32]| o.fill(0.0)), RATE, 2);
    a.set_bus(ae);
    let _host_audio = audio_thread(hr, stop.clone());
    let a_peak = audio_thread(ar, stop.clone());

    // a stranger is refused
    let s = net();
    let hid: weirdnet_net::PeerId = h.me().as_str().parse().unwrap();
    let haddrs: Vec<weirdnet_net::Multiaddr> = h.addrs().iter().map(|x| x.parse().unwrap()).collect();
    let info = h.stream_on().unwrap();
    assert_eq!(info.param("sample_rate"), Some("48000"));
    let r = s.block_on(Subscriber::connect(s.node(), hid, &haddrs, &StreamId::new(MASTER), SubscribeOptions::default()));
    assert!(matches!(r, Err(StreamError::Refused(_))), "a stranger is refused");

    // b subscribes and never reads; a listens
    let _stalled = b.block_on(Subscriber::connect(b.node(), hid, &haddrs, &StreamId::new(MASTER), SubscribeOptions::default())).unwrap();
    a.listen_on(MASTER, Start::Live).unwrap();
    std::thread::sleep(Duration::from_secs(4));
    let st = a.listen_stats();
    println!("listen-along loopback: {}", st.line());
    assert!(*a_peak.lock().unwrap() > 0.3, "a hears the tone");
    assert!(st.frames >= 300, "about 100 frames a second: {}", st.frames);
    assert_eq!(st.missed, 0, "the stalled listener does not cost a anything");
    assert!(st.delay_ms_mean < 50.0, "loopback delay {}", st.delay_ms_mean);
    assert_eq!(h.listeners().len(), 2);

    // the take plays from one second in
    h.stream_off();
    a.listen_off();
    std::thread::sleep(Duration::from_millis(300));
    let first = b.block_on(async {
        let mut t = Subscriber::connect(
            b.node(),
            hid,
            &haddrs,
            &StreamId::new(TAKE),
            SubscribeOptions { start: Start::At(RATE as u64), ..Default::default() },
        )
        .await
        .unwrap();
        match t.next().await {
            Some(StreamEvent::Frame(f)) => f.pts,
            other => panic!("{other:?}"),
        }
    });
    assert_eq!(first, RATE as u64, "the take starts at the asked position");
    stop.store(true, Ordering::Relaxed);
}
