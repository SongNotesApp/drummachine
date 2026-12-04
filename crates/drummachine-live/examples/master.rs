//! The headless master and recorder (P6e), on weirdnet-audio-record.
//!
//! `cargo run --release -p drummachine-live --example master -- [--seconds S] [--out DIR] [--tempo BPM]`
//!
//! It finds the running instances in the registry (start some with the `follower` example or
//! `drummachine --follow`), prepares them, starts them on one session time, keeps them together
//! with beacons, records each one's dry output and device output, stops them, and writes the
//! take to DIR: one WAV per source, `mix.wav` (the sum of the dry stems) and `manifest.json`
//! (each source's start, length, latency record and offset).
//! `--tempo BPM` sends a Tempo message first: the windows retime their projects to it.
use drummachine_live::NetConfig;
use drummachine_live::instance::Registry;
use drummachine_live::master::{Master, RecordOptions, take_of};
use std::time::Duration;

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seconds: f64 = arg(&args, "--seconds", 5.0);
    let out: String = arg(&args, "--out", std::env::temp_dir().join("drummachine-take").display().to_string());
    let net = NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false };
    let master = Master::start(weirdnet_net::Keypair::generate_ed25519(), &Registry::default_dir(), &net)?;
    let mut entries = master.instances();
    for _ in 0..50 {
        if !entries.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        entries = master.instances();
    }
    if entries.is_empty() {
        return Err(format!("no instances in {}", Registry::default_dir().display()));
    }
    println!("master {}: {} instances: {}", master.id, entries.len(), entries.iter().map(|e| e.instance.to_string()).collect::<Vec<_>>().join(", "));
    let tempo: f32 = arg(&args, "--tempo", 0.0);
    if tempo > 0.0 {
        // before the take, so every loop length is known when the instances say ready
        master.set_tempo(&entries, tempo)?;
        println!("asked for tempo {tempo}");
        std::thread::sleep(Duration::from_millis(500));
    }
    let recorded = master.record(&entries, "starter", &RecordOptions { seconds, ..Default::default() })?;
    for r in &recorded {
        println!(
            "{}: start rtt {:.2} ms, output latency {} frames, dry {} frames, out {} frames, duplicates {:?}",
            r.entry.instance,
            r.start_rtt.as_secs_f64() * 1000.0,
            r.output_latency,
            r.dry.as_ref().map_or(0, |s| s.frames()),
            r.out.as_ref().map_or(0, |s| s.frames()),
            r.duplicates
        );
    }
    let take = take_of("drummachine-take", &recorded)?;
    let dir = std::path::PathBuf::from(&out);
    take.write(&dir).map_err(|e| e.to_string())?;
    let (start, end) = take.range();
    println!("take: {} sources, aligned range {start}..{end} ({} frames) in {}", take.manifest().sources.len(), end - start, dir.display());
    for s in &take.manifest().sources {
        println!(
            "  {} {:?} start {} frames {} latency {} offset {} gaps {}",
            s.id,
            s.kind,
            s.start,
            s.frames,
            s.latency.frames,
            s.offset(),
            s.gaps.len()
        );
    }
    Ok(())
}
