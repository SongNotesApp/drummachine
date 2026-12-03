//! S4: the drum machine follows the session transport. A weirdnet-songnotes host on a clock 3 s
//! ahead of the engine's starts the session and changes the tempo on a bar; the follower syncs in
//! process, and [`SuiteFollow`] starts the engine on the plan, asks for the new tempo at the bar,
//! keeps the follower within a block, and stops with the session.
use drummachine_live::clocked::Clocked;
use drummachine_live::follow::Action;
use drummachine_live::suite::{Step, SuiteFollow};
use std::time::{Duration, Instant};
use weirdnet_audio_engine::{EngineOptions, SinkConfig};
use weirdnet_songnotes::transport::{Ready, TransportFollower, TransportHost};

const S: u64 = 1_000_000_000;

#[test]
fn the_drum_machine_starts_changes_tempo_and_stops_with_the_session() {
    let rate = 48_000;
    let mut store = drummachine_core::MemoryStore::new();
    let mut project = drummachine_core::starter::starter_project(&mut store).unwrap();
    let registry = weirdnet_audio_plugin::Registry::with_builtins();
    let (mut live, audio) = drummachine_core::Live::new(SinkConfig::new(rate, 2), EngineOptions::default()).unwrap();
    live.set_project(&project, &store, &registry).unwrap();
    let _device = Clocked::start(audio.into_render(), rate, 2, 256, 0.0);
    let clock = SuiteFollow::engine_clock(&live);
    let host_now = || clock() + 3 * S;
    let mut host = TransportHost::new(90.0, 4);
    host.set_lead_ns(S / 2);
    let mut follower = TransportFollower::new();
    follower.set_ready(Ready { app: "drummachine".into(), instance: "test".into(), output_latency_frames: 0, sample_rate: rate });
    let mut follow = SuiteFollow::new(256, project.tempo.bpm);
    assert_ne!(project.tempo.bpm, 90.0, "the starter project plays at another tempo, so the first segment asks for 90");

    let run = |host: &mut TransportHost,
               follower: &mut TransportFollower,
               follow: &mut SuiteFollow,
               live: &mut drummachine_core::Live,
               project: &mut drummachine_core::Project,
               ms: u64,
               settle_ms: u64| {
        let (mut steps, mut worst) = (Vec::new(), 0i64);
        let t0 = Instant::now();
        let mut last_sync = None::<Instant>;
        while t0.elapsed() < Duration::from_millis(ms) {
            if last_sync.is_none_or(|t| t.elapsed() > Duration::from_millis(50)) {
                let req = follower.sync_request(clock());
                let resp = host.handle("dm", req, host_now(), false).unwrap();
                follower.on_answer(resp, clock());
                last_sync = Some(Instant::now());
            }
            match follow.tick(live, follower) {
                Some(Step::Tempo(bpm)) => {
                    project.set_tempo(bpm).unwrap();
                    live.set_project(project, &store, &registry).unwrap();
                    steps.push(Step::Tempo(bpm));
                }
                Some(s) => steps.push(s),
                None => {}
            }
            if t0.elapsed() > Duration::from_millis(settle_ms) && live.timing().playing {
                worst = worst.max(follow.run.follower.last_error.abs());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        (steps, worst)
    };

    let (steps, _) = run(&mut host, &mut follower, &mut follow, &mut live, &mut project, 300, 300);
    let offset = follower.offset_ns().expect("synced");
    assert!((offset - 3 * S as i64).abs() < 2_000_000, "the follower measured the 3 s offset: {offset}");
    assert!(!live.timing().playing, "nothing plays before the session starts");
    assert!(steps.is_empty(), "{steps:?}");

    let at = host.start(host_now());
    let (steps, worst) = run(&mut host, &mut follower, &mut follow, &mut live, &mut project, 1500, 1000);
    assert!(live.timing().playing, "playing from the session's start");
    assert_eq!(steps.first(), Some(&Step::Tempo(90.0)), "the session's tempo first: {steps:?}");
    assert_eq!(project.tempo.bpm, 90.0);
    assert!(steps.iter().any(|s| matches!(s, Step::Did(Action::Start(_)))), "started: {steps:?}");
    assert!(worst <= 256, "within a block once started: worst {worst} frames");
    assert!(host_now() > at);

    let landed = host.set_tempo(120.0, host_now()).expect("rolling");
    let wait = (landed - host_now()) / 1_000_000 + 1000;
    let (steps, worst) = run(&mut host, &mut follower, &mut follow, &mut live, &mut project, wait, wait - 400);
    assert_eq!(steps.first(), Some(&Step::Tempo(120.0)), "the new tempo at the bar: {steps:?}");
    assert_eq!(project.tempo.bpm, 120.0);
    assert!(live.timing().playing);
    assert!(worst <= 256, "within a block after the change: worst {worst} frames");

    host.stop(host_now());
    let (steps, _) = run(&mut host, &mut follower, &mut follow, &mut live, &mut project, 400, 400);
    assert!(!live.timing().playing, "stopped with the session: {steps:?}");
}
