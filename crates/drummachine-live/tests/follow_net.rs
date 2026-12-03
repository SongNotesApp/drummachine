//! P6e acceptance on manual sinks: two headless instances (256 and 480-frame blocks, device
//! clocks 1000 ppm fast and slow, an extreme that makes the 256-frame one correct within the run, output latencies 0 and 1024 frames) started by a headless
//! master begin on the same session time within one audio block and stay together, and the
//! master's take has stems of equal length, a mix equal to their sum, each source's latency
//! record, and device outputs that line up with the dry stems once aligned.
use drummachine_live::NetConfig;
use drummachine_live::headless::{Headless, HeadlessOptions, engine_ns_of};
use drummachine_live::instance::InstanceId;
use drummachine_live::master::{Master, RecordOptions, take_of};
use std::time::{Duration, Instant};
use weirdnet_audio_record::{SourceKind, estimate_offset};
use weirdnet_net::Keypair;

/// The left channel of a quarter second, half a second in (a correlation over the whole take is
/// slow in a debug build).
fn left(x: &[f32]) -> Vec<f32> {
    x.chunks(2).skip(24_000).take(12_000).map(|c| c[0]).collect()
}

/// Where an instance's transport is at instant `at`, in absolute frames, if it follows a plan.
fn position(h: &Headless, at: Instant) -> Option<f64> {
    let t = h.live.timing();
    if !t.playing {
        return None;
    }
    let (lf, _) = h.live.loop_size();
    let abs = h.run.follower.abs_of(t.transport_frame, t.callback_ns, t.sample_rate, lf)?;
    let ns = engine_ns_of(&h.live, at) as f64;
    Some(abs as f64 + (ns - t.callback_ns as f64) * f64::from(t.sample_rate) / 1e9)
}

#[test]
fn a_master_starts_two_instances_together_and_records_an_aligned_take() {
    let t0 = Instant::now();
    let reg = std::env::temp_dir().join(format!("dm-follow-net-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&reg);
    let mut a_opts = HeadlessOptions::new(InstanceId::named("left").unwrap(), &reg);
    a_opts.drift_ppm = 1000.0;
    let mut b_opts = HeadlessOptions::new(InstanceId::named("right").unwrap(), &reg);
    b_opts.block = 480;
    b_opts.drift_ppm = -1000.0;
    b_opts.output_latency = 1024;
    let mut a = Headless::start(&a_opts, Keypair::generate_ed25519()).unwrap();
    let mut b = Headless::start(&b_opts, Keypair::generate_ed25519()).unwrap();
    let net = NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false };
    let master = Master::start(Keypair::generate_ed25519(), &reg, &net).unwrap();
    eprintln!("setup {:?}", t0.elapsed());
    let entries = master.instances();
    assert_eq!(entries.len(), 2, "both instances are in the registry: {entries:?}");
    let opts = RecordOptions { seconds: 4.0, ..Default::default() };
    let rec = std::thread::spawn(move || {
        let r = master.record(&entries, "starter", &opts);
        (master, r)
    });
    let (mut first, mut worst, mut both_since) = (None::<f64>, 0.0f64, None::<Instant>);
    let mut log = Vec::new();
    while !rec.is_finished() {
        log.extend(a.step().into_iter().map(|l| format!("left: {l}")));
        log.extend(b.step().into_iter().map(|l| format!("right: {l}")));
        let now = Instant::now();
        if let (Some(pa), Some(pb)) = (position(&a, now), position(&b, now)) {
            let d = pa - pb;
            let since = *both_since.get_or_insert(now);
            if first.is_none() && now - since > Duration::from_millis(30) {
                first = Some(d);
            }
            if now - since > Duration::from_secs(1) {
                worst = worst.max(d.abs());
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    eprintln!("recorded {:?}", t0.elapsed());
    let (_master, recorded) = rec.join().unwrap();
    let recorded = recorded.unwrap();
    for l in &log {
        eprintln!("{l}");
    }
    let first = first.expect("both played");
    eprintln!(
        "start difference {first:.1} frames, worst after 1 s {worst:.1} frames; corrections {} {}; worst follower error {} {}",
        a.run.follower.corrections, b.run.follower.corrections, a.run.follower.worst_error, b.run.follower.worst_error
    );
    // Same session time within one audio block (the larger is 480 frames), and together after.
    assert!(first.abs() <= 480.0, "start difference {first} frames");
    assert!(worst <= 480.0, "worst difference {worst} frames");
    assert!(a.run.follower.corrections >= 1, "1000 ppm over 4 s passes the 128-frame tolerance");

    let take = take_of("p6e-test", &recorded).unwrap();
    let m = take.manifest();
    assert_eq!(m.sources.len(), 4, "{m:#?}");
    let out_b = m.sources.iter().find(|s| s.id == "drummachine.right/out").unwrap();
    assert_eq!((out_b.kind, out_b.latency.frames, out_b.offset()), (SourceKind::DeviceOutput, 1024, 1024));
    let out_a = m.sources.iter().find(|s| s.id == "drummachine.left/out").unwrap();
    assert_eq!(out_a.latency.frames, 0);
    let aligned: Vec<(String, Vec<f32>)> = m.sources.iter().map(|s| (s.id.clone(), take.aligned(&s.id).unwrap())).collect();
    let len = aligned[0].1.len();
    assert!(aligned.iter().all(|(_, v)| v.len() == len), "equal lengths");
    assert!(len / 2 > 3 * 48_000, "over 3 s recorded: {} frames", len / 2);
    // The mix is the sum of the stems.
    let mix = take.render_mix().unwrap();
    let dry: Vec<&Vec<f32>> = aligned.iter().filter(|(id, _)| id.ends_with("/dry")).map(|(_, v)| v).collect();
    let err = mix.iter().enumerate().map(|(i, v)| (v - dry.iter().map(|d| d[i]).sum::<f32>()).abs()).fold(0.0f32, f32::max);
    assert!(err < 1e-6, "mix minus sum {err}");
    // Device outputs line up with their dry stems once the latency records are applied, and the
    // two instances' stems line up with each other.
    let get = |id: &str| left(&aligned.iter().find(|(i, _)| i == id).unwrap().1);
    let (da, oa, db, ob) = (get("drummachine.left/dry"), get("drummachine.left/out"), get("drummachine.right/dry"), get("drummachine.right/out"));
    let energy: f32 = da.iter().map(|v| v * v).sum();
    assert!(energy > 1.0, "the compared window has sound: {energy}");
    let lag_a = estimate_offset(&da, &oa, 600);
    let lag_b = estimate_offset(&db, &ob, 600);
    let lag_ab = estimate_offset(&da, &db, 600);
    eprintln!("aligned lags: left out {lag_a}, right out {lag_b}, left-right dry {lag_ab} frames; {len} samples", len = len);
    assert!(lag_a.abs() <= 2 && lag_b.abs() <= 2 && lag_ab.abs() <= 2, "{lag_a} {lag_b} {lag_ab}");
    let raw_b = out_b.start as i64 - m.sources.iter().find(|s| s.id == "drummachine.right/dry").unwrap().start as i64;
    assert!((raw_b - 1024).abs() <= 480, "the raw device output is heard 1024 frames late: {raw_b}");
    let dir = reg.join("take");
    take.write(&dir).unwrap();
    assert!(dir.join("manifest.json").exists() && dir.join("mix.wav").exists());
    eprintln!("checked {:?}", t0.elapsed());
    drop((a, b));
    eprintln!("dropped {:?}", t0.elapsed());
    let _ = std::fs::remove_dir_all(&reg);
}
