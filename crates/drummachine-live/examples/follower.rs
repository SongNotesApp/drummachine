//! A headless drum machine instance that a local master can start, follow and record (P6e).
//!
//! `cargo run --release -p drummachine-live --example follower -- NAME [--block N] [--drift PPM]
//! [--latency FRAMES] [--seconds S]`
//!
//! It plays the starter project on a clocked sink (no device), lists itself in the registry
//! (`DRUMMACHINE_REGISTRY` or `$XDG_RUNTIME_DIR/songnotes/instances`), and prints what the
//! master asks. Every 100 ms while following it prints `pos WALL_US ABS_FRAMES`: its transport
//! position at that wall-clock time, so two instances' lines can be compared.
use drummachine_live::headless::{Headless, HeadlessOptions, engine_ns_of};
use drummachine_live::instance::{InstanceId, Registry};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn arg<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = args.first().cloned().unwrap_or_else(|| InstanceId::fresh().0);
    let id = InstanceId::named(&name).ok_or("an instance name is letters, digits, - and _")?;
    let mut opts = HeadlessOptions::new(id, &Registry::default_dir());
    opts.block = arg(&args, "--block", 256);
    opts.drift_ppm = arg(&args, "--drift", 0.0);
    opts.output_latency = arg(&args, "--latency", 0);
    let seconds: f64 = arg(&args, "--seconds", 30.0);
    let mut h = Headless::start(&opts, weirdnet_net::Keypair::generate_ed25519())?;
    println!("instance {} peer {} block {} drift {} ppm latency {} frames", h.id, h.net.me(), opts.block, opts.drift_ppm, opts.output_latency);
    let start = Instant::now();
    let mut next_pos = Instant::now();
    let mut stopped_at = None;
    while start.elapsed().as_secs_f64() < seconds {
        for l in h.step() {
            println!("{l}");
            if l.contains("follow Stop") {
                stopped_at = Some(Instant::now());
            }
        }
        if Instant::now() >= next_pos {
            next_pos += Duration::from_millis(100);
            let t = h.live.timing();
            let (lf, _) = h.live.loop_size();
            if t.playing
                && let Some(abs) = h.run.follower.abs_of(t.transport_frame, t.callback_ns, t.sample_rate, lf)
            {
                let now = Instant::now();
                let wall = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
                let ns = engine_ns_of(&h.live, now) as f64;
                let pos = abs as f64 + (ns - t.callback_ns as f64) * f64::from(t.sample_rate) / 1e9;
                println!("pos {wall} {pos:.1}");
            }
        }
        if stopped_at.is_some_and(|s| s.elapsed() > Duration::from_millis(500)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    let f = &h.run.follower;
    println!(
        "done: corrections {} (put off to miss a hit {}) worst error {} frames last error {} frames clock offset {:?} ns blocks {} skips {}",
        f.corrections,
        f.deferrals,
        f.worst_error,
        f.last_error,
        f.clock().offset(),
        h.sink.stats.blocks.load(std::sync::atomic::Ordering::Relaxed),
        h.sink.stats.skips.load(std::sync::atomic::Ordering::Relaxed)
    );
    Ok(())
}
