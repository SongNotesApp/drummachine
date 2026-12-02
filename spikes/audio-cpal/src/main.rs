//! Spike 1: the thin engine on cpal. Enumerate, then output callback jitter and round-trip latency through a
//! private PipeWire null sink (output to the sink, input from its monitor). Refuses to run unless
//! PIPEWIRE_RUNTIME_DIR points at a private instance, so it can never play into the user's audio session.
//! Spike code, not shipped.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Error, HostId, InputCallbackInfo, OutputCallbackInfo, StreamConfig, StreamInstant};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RATE: u32 = 48_000;
const IMPULSE_EVERY: u64 = 12_000; // 250 ms
const MAX_EVENTS: usize = 4096;
const MAX_INTERVALS: usize = 200_000;
static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn wall_ns(extra_frames: u64) -> u64 {
    BASE.get_or_init(Instant::now).elapsed().as_nanos() as u64 + extra_frames * 1_000_000_000 / RATE as u64
}

/// Fixed-size log the audio callbacks write to without locking or allocating.
struct Log {
    v: Vec<AtomicU64>,
    n: AtomicUsize,
}
impl Log {
    fn new(cap: usize) -> Arc<Self> {
        Arc::new(Log { v: (0..cap).map(|_| AtomicU64::new(0)).collect(), n: AtomicUsize::new(0) })
    }
    fn push(&self, x: u64) {
        let i = self.n.fetch_add(1, Relaxed);
        if i < self.v.len() {
            self.v[i].store(x, Relaxed);
        }
    }
    fn take(&self) -> Vec<u64> {
        let n = self.n.load(Relaxed).min(self.v.len());
        self.v[..n].iter().map(|a| a.load(Relaxed)).collect()
    }
}

fn nanos(t: StreamInstant, extra_frames: u64) -> u64 {
    let t = t.checked_add(Duration::from_nanos(extra_frames * 1_000_000_000 / RATE as u64)).unwrap_or(t);
    t.duration_since(StreamInstant::ZERO).as_nanos() as u64
}

fn stats(mut v: Vec<f64>) -> (f64, f64, f64, f64, f64) {
    if v.is_empty() {
        return (f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
    (mean, sd, v[0], v[(v.len() as f64 * 0.99) as usize - (v.len() > 1) as usize], *v.last().unwrap())
}

struct Run {
    buffer: u32,
    callbacks: usize,
    frames_per_cb: (u32, u32),
    interval_ms: (f64, f64, f64, f64, f64),
    emitted: usize,
    detected: usize,
    rt_ms: (f64, f64, f64, f64, f64),
    wall_rt_ms: (f64, f64, f64, f64, f64),
    messages: Vec<String>,
    xruns: u32,
    other_errors: u32,
    nominal_ms: f64,
}

fn one(host: &cpal::Host, buffer: u32, seconds: u64) -> anyhow::Result<Run> {
    let id = "pipewire:dm-null-sink".parse().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let dev_out = host.device_by_id(&id).ok_or_else(|| anyhow::anyhow!("no null sink output"))?;
    let dev_in = host.device_by_id(&id).ok_or_else(|| anyhow::anyhow!("no null sink input"))?;
    let cfg = StreamConfig { channels: 2, sample_rate: RATE, buffer_size: BufferSize::Fixed(buffer) };

    let (play_log, cap_log, interval_log) = (Log::new(MAX_EVENTS), Log::new(MAX_EVENTS), Log::new(MAX_INTERVALS));
    let (wall_play, wall_cap) = (Log::new(MAX_EVENTS), Log::new(MAX_EVENTS));
    let messages: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let (min_f, max_f, xr, oe) = (Arc::new(AtomicU32::new(u32::MAX)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));

    let (pl, il, mn, mx, wp) = (play_log.clone(), interval_log.clone(), min_f.clone(), max_f.clone(), wall_play.clone());
    let mut counter: u64 = 0;
    let mut last: Option<Instant> = None;
    let (xr1, oe1, msgs) = (xr.clone(), oe.clone(), messages.clone());
    let err = move |e: Error| match e.kind() {
        cpal::ErrorKind::Xrun => {
            xr1.fetch_add(1, Relaxed);
        }
        _ => {
            msgs.lock().unwrap().push(format!("{e}"));
            oe1.fetch_add(1, Relaxed);
        }
    };
    let out = dev_out.build_output_stream(
        cfg,
        move |data: &mut [f32], info: &OutputCallbackInfo| {
            let now = Instant::now();
            if let Some(l) = last {
                il.push(now.duration_since(l).as_nanos() as u64);
            }
            last = Some(now);
            let frames = data.len() / 2;
            mn.fetch_min(frames as u32, Relaxed);
            mx.fetch_max(frames as u32, Relaxed);
            data.fill(0.0);
            let play = info.timestamp().playback;
            for i in 0..frames {
                if (counter + i as u64) % IMPULSE_EVERY == 0 && counter + i as u64 > 0 {
                    data[i * 2] = 0.9;
                    data[i * 2 + 1] = 0.9;
                    pl.push(nanos(play, i as u64));
                    wp.push(wall_ns(i as u64));
                }
            }
            counter += frames as u64;
        },
        err.clone(),
        None,
    )?;
    let (cl, wc) = (cap_log.clone(), wall_cap.clone());
    let mut refractory: u64 = 0;
    let inp = dev_in.build_input_stream(
        cfg,
        move |data: &[f32], info: &InputCallbackInfo| {
            let cap = info.timestamp().capture;
            let frames = data.len() / 2;
            for i in 0..frames {
                if refractory > 0 {
                    refractory -= 1;
                } else if data[i * 2].abs() > 0.3 {
                    cl.push(nanos(cap, i as u64));
                    wc.push(wall_ns(i as u64));
                    refractory = IMPULSE_EVERY / 2;
                }
            }
        },
        err,
        None,
    )?;
    inp.play()?;
    out.play()?;
    std::thread::sleep(Duration::from_secs(seconds));
    drop(out);
    drop(inp);

    let plays = play_log.take();
    let caps = cap_log.take();
    let intervals: Vec<f64> = interval_log.take().iter().skip(5).map(|n| *n as f64 / 1e6).collect();
    // Pair each detected impulse with the nearest earlier playback time.
    let mut rts = Vec::new();
    for c in &caps {
        if let Some(p) = plays.iter().rev().find(|p| **p <= *c + 1_000_000) {
            rts.push((*c as f64 - *p as f64) / 1e6);
        }
    }
    let (wp, wc) = (wall_play.take(), wall_cap.take());
    let wall: Vec<f64> = wc.iter().filter_map(|c| wp.iter().rev().find(|p| **p <= *c + 1_000_000).map(|p| (*c as f64 - *p as f64) / 1e6)).collect();
    Ok(Run {
        wall_rt_ms: stats(wall),
        messages: messages.lock().unwrap().clone(),
        buffer,
        callbacks: intervals.len() + 1,
        frames_per_cb: (min_f.load(Relaxed), max_f.load(Relaxed)),
        interval_ms: stats(intervals),
        emitted: plays.len(),
        detected: caps.len(),
        rt_ms: stats(rts),
        xruns: xr.load(Relaxed),
        other_errors: oe.load(Relaxed),
        nominal_ms: buffer as f64 * 1000.0 / RATE as f64,
    })
}

fn main() -> anyhow::Result<()> {
    let rt = std::env::var("PIPEWIRE_RUNTIME_DIR").unwrap_or_default();
    if !rt.starts_with("/tmp/dm-pw.") || std::env::var("WAYLAND_DISPLAY").is_ok() {
        anyhow::bail!("refusing to run: use scripts/run.sh (private PipeWire, env -i)");
    }
    let host = cpal::host_from_id(HostId::PipeWire)?;
    if let Ok(n) = std::env::var("DM_LOAD").map(|s| s.parse::<usize>().unwrap_or(0)) {
        println!("CPU load: {n} busy threads on {} logical cores", std::thread::available_parallelism().map_or(0, |n| n.get()));
        for _ in 0..n {
            std::thread::spawn(|| {
                let mut x = 1u64;
                loop {
                    x = std::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
                }
            });
        }
    }
    let seconds: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(15);
    let sizes: Vec<u32> = std::env::args().skip(2).filter_map(|s| s.parse().ok()).collect();
    let sizes = if sizes.is_empty() { vec![64, 128, 256, 512, 1024] } else { sizes };
    println!("cpal 0.18.2 PipeWire host, private PipeWire 1.6.9, null sink, 48 kHz stereo f32, {seconds} s per size, one impulse every 250 ms");
    println!("| buffer (frames) | nominal | callback interval mean / sd / p99 / max (ms) | frames per callback | impulses out / back | cpal-timestamp round trip mean / sd / min / p99 / max (ms) | engine write-to-read round trip mean / sd / min / p99 / max (ms) | xruns | other errors |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for b in sizes {
        match one(&host, b, seconds) {
            Ok(r) => {
                for m in r.messages.iter().take(3) {
                    println!("stream message: {m}");
                }
                println!(
                "| {} | {:.2} ms | {:.2} / {:.2} / {:.2} / {:.2} | {}..{} | {} / {} | {:.2} / {:.2} / {:.2} / {:.2} / {:.2} | {:.2} / {:.2} / {:.2} / {:.2} / {:.2} | {} | {} |",
                r.buffer, r.nominal_ms, r.interval_ms.0, r.interval_ms.1, r.interval_ms.3, r.interval_ms.4, r.frames_per_cb.0, r.frames_per_cb.1, r.emitted, r.detected,
                r.rt_ms.0, r.rt_ms.1, r.rt_ms.2, r.rt_ms.3, r.rt_ms.4, r.wall_rt_ms.0, r.wall_rt_ms.1, r.wall_rt_ms.2, r.wall_rt_ms.3, r.wall_rt_ms.4, r.xruns, r.other_errors
            )
            }
            Err(e) => println!("| {b} | failed: {e} |"),
        }
        let _ = r_unused();
    }
    Ok(())
}

fn r_unused() {}
