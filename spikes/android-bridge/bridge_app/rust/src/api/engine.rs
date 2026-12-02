//! Spike 2: the cpal engine path inside an Android app, through flutter_rust_bridge.
//! A dedicated thread owns the cpal stream (cpal::Stream is not Send everywhere). The callback only touches atomics.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, StreamConfig};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;


const CLICK_FRAMES: usize = 96; // 2 ms at 48 kHz

pub struct EngineStats {
    pub status: String,
    pub callbacks: u64,
    pub frames_min: u32,
    pub frames_max: u32,
    pub interval_mean_ms: f64,
    pub interval_max_ms: f64,
    pub playback_latency_ms: f64,
    pub xruns: u32,
}

/// Starts a quiet 220 Hz tone on the default output device. Returns a one-line report.
pub fn start_engine(sample_rate: u32, buffer_frames: u32) -> String {
    let Some(shared) = crate::shared::init() else {
        return "already started".into();
    };
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let res = (|| -> Result<cpal::Stream, String> {
            let host = cpal::default_host();
            let dev = host.default_output_device().ok_or("no default output device")?;
            let name = dev.description().map(|d| d.to_string()).unwrap_or_else(|_| "?".into());
            let cfg = StreamConfig {
                channels: 2,
                sample_rate,
                buffer_size: if buffer_frames == 0 { BufferSize::Default } else { BufferSize::Fixed(buffer_frames) },
            };
            let mut last: Option<Instant> = None;
            let mut last_tap = 0u64;
            let mut click_at: Option<usize> = None;
            let sh = shared.clone();
            let stream = dev
                .build_output_stream(
                    cfg,
                    move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                        let now = Instant::now();
                        if let Some(l) = last {
                            let d = now.duration_since(l).as_nanos() as u64;
                            sh.interval_sum_ns.fetch_add(d, Relaxed);
                            sh.interval_max_ns.fetch_max(d, Relaxed);
                        }
                        last = Some(now);
                        let frames = (data.len() / 2) as u32;
                        sh.frames_min.fetch_min(frames, Relaxed);
                        sh.frames_max.fetch_max(frames, Relaxed);
                        let ts = info.timestamp();
                        sh.latency_ns.store(ts.playback.duration_since(ts.callback).as_nanos() as u64, Relaxed);
                        // Spike 7: a tap request starts a 2 ms click at the first frame of this buffer. Atomics only, no allocation.
                        let seq = sh.tap_seq.load(Relaxed);
                        if seq != last_tap {
                            last_tap = seq;
                            click_at = Some(0);
                            sh.done_callback_ns.store(crate::shared::mono_ns(), Relaxed);
                            sh.done_buffer_ns.store(sh.latency_ns.load(Relaxed), Relaxed);
                            sh.done_seq.store(seq, Relaxed);
                        }
                        for f in data.chunks_mut(2) {
                            let v = match click_at {
                                Some(n) if n < CLICK_FRAMES => {
                                    click_at = Some(n + 1);
                                    let t = n as f32 / sample_rate as f32;
                                    (t * 1500.0 * std::f32::consts::TAU).sin() * (-t / 0.0004).exp() * 0.6
                                }
                                _ => 0.0,
                            };
                            f.fill(v);
                        }
                        sh.callbacks.fetch_add(1, Relaxed);
                    },
                    {
                        let sh = shared.clone();
                        move |e| {
                            if matches!(e.kind(), cpal::ErrorKind::Xrun) {
                                sh.xruns.fetch_add(1, Relaxed);
                            } else {
                                *sh.status.lock().unwrap() = format!("stream error: {e}");
                            }
                        }
                    },
                    None,
                )
                .map_err(|e| format!("build_output_stream: {e}"))?;
            stream.play().map_err(|e| format!("play: {e}"))?;
            *shared.status.lock().unwrap() = format!("running on {name:?}");
            Ok(stream)
        })();
        match res {
            Ok(stream) => {
                let _ = tx.send(shared.status.lock().unwrap().clone());
                // Keep the stream alive for the life of the process.
                let _keep = stream;
                loop {
                    std::thread::park();
                }
            }
            Err(e) => {
                *shared.status.lock().unwrap() = e.clone();
                let _ = tx.send(e);
            }
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or_else(|_| "timed out starting the stream".into())
}

pub fn engine_stats() -> EngineStats {
    let Some(s) = crate::shared::get() else {
        return EngineStats { status: "not started".into(), callbacks: 0, frames_min: 0, frames_max: 0, interval_mean_ms: 0.0, interval_max_ms: 0.0, playback_latency_ms: 0.0, xruns: 0 };
    };
    let n = s.callbacks.load(Relaxed);
    EngineStats {
        status: s.status.lock().unwrap().clone(),
        callbacks: n,
        frames_min: s.frames_min.load(Relaxed),
        frames_max: s.frames_max.load(Relaxed),
        interval_mean_ms: if n > 1 { s.interval_sum_ns.load(Relaxed) as f64 / (n - 1) as f64 / 1e6 } else { 0.0 },
        interval_max_ms: s.interval_max_ns.load(Relaxed) as f64 / 1e6,
        playback_latency_ms: s.latency_ns.load(Relaxed) as f64 / 1e6,
        xruns: s.xruns.load(Relaxed),
    }
}

/// Stretches and pitch-shifts one second of a tone with signalsmith-stretch (a C++ library built by the NDK here), 50 times.
pub fn stretch_probe() -> String {
    const SR: u32 = 48_000;
    let input: Vec<f32> = (0..SR).map(|i| (i as f32 / SR as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.3).collect();
    let mut s = signalsmith_stretch::Stretch::preset_default(1, SR);
    let out_len = (SR as f32 / 1.25) as usize;
    let mut out = vec![0f32; out_len];
    let t = Instant::now();
    for _ in 0..50 {
        s.reset();
        s.set_transpose_factor_semitones(5.0, None);
        s.exact(&input[..], &mut out[..]);
    }
    let per = t.elapsed().as_secs_f64() * 1000.0 / 50.0;
    let peak = out.iter().fold(0f32, |m, v| m.max(v.abs()));
    format!("signalsmith 1 s tone, 1.25x and +5 semitones: {per:.2} ms per run, output {out_len} frames, peak {peak:.3}")
}


/// What one tap cost, in milliseconds, up to the moment the click's first sample is handed to the device.
pub struct TapReport {
    pub seq: u64,
    /// From the touch event's own timestamp to the Rust call (Android input dispatch, Flutter's engine, the Dart handler, the bridge).
    /// Negative or very large means Flutter's event clock is not CLOCK_MONOTONIC on this device and the number is meaningless.
    pub input_to_bridge_ms: f64,
    /// From the Rust call to the audio callback that wrote the click (up to one buffer).
    pub bridge_to_callback_ms: f64,
    /// cpal's estimate of the time from that callback to the sample leaving the device.
    pub buffer_ms: f64,
}

/// Asks for a click, as the first thing a touch handler does. `event_micros` is the touch event's timestamp in microseconds (Dart's
/// `PointerEvent.timeStamp.inMicroseconds`). Synchronous on purpose: it only stores atomics, so there is no thread-pool hop. Returns the tap's number.
#[flutter_rust_bridge::frb(sync)]
pub fn trigger_tap(event_micros: i64) -> u64 {
    let Some(s) = crate::shared::get() else { return 0 };
    s.tap_event_ns.store(event_micros.saturating_mul(1000), Relaxed);
    s.tap_enter_ns.store(crate::shared::mono_ns(), Relaxed);
    s.tap_seq.fetch_add(1, Relaxed) + 1
}

/// The report for tap `seq`, once the audio callback has written its click (poll a few times); `None` before that.
pub fn tap_report(seq: u64) -> Option<TapReport> {
    let s = crate::shared::get()?;
    if s.done_seq.load(Relaxed) < seq || seq == 0 {
        return None;
    }
    let enter = s.tap_enter_ns.load(Relaxed) as f64;
    let cb = s.done_callback_ns.load(Relaxed) as f64;
    Some(TapReport {
        seq,
        input_to_bridge_ms: (enter - s.tap_event_ns.load(Relaxed) as f64) / 1e6,
        bridge_to_callback_ms: (cb - enter) / 1e6,
        buffer_ms: s.done_buffer_ns.load(Relaxed) as f64 / 1e6,
    })
}
