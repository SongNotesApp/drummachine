//! Spike 2: the cpal engine path inside an Android app, through flutter_rust_bridge.
//! A dedicated thread owns the cpal stream (cpal::Stream is not Send everywhere). The callback only touches atomics.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, StreamConfig};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;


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
            let mut phase = 0f32;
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
                        for f in data.chunks_mut(2) {
                            phase = (phase + 220.0 / sample_rate as f32).fract();
                            f.fill((phase * std::f32::consts::TAU).sin() * 0.02);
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
