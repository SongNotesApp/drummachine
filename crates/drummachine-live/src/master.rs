//! A headless master (P6e): finds the user's instances in the local registry, prepares them,
//! starts them on one session time, keeps them together with beacons, and records each one's
//! dry output (a stem) and device output into a take with a manifest (weirdnet-audio-record):
//! each source's latency record and offset, stems of equal length when aligned, and a mix
//! equal to their sum.
use crate::follow::Transport;
use crate::instance::{Entry, InstanceId, Output, Registered, Registry, Role};
use crate::stage::marker_of;
use crate::{LiveNet, NetConfig, lock};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_audio_record::{LatencyQuality, LatencyRecord, SourceKind, Stem, StemRecorder, Take};
use weirdnet_audio_stream::{StreamEvent, StreamId, SubscribeOptions};
use weirdnet_net::{Keypair, Multiaddr, PeerId};

/// How long to run.
#[derive(Clone, Debug)]
pub struct RecordOptions {
    /// Seconds of playing to record.
    pub seconds: f64,
    /// How far ahead of now the start is set.
    pub lead: Duration,
    /// Beacon period.
    pub beacon: Duration,
}

impl Default for RecordOptions {
    fn default() -> Self {
        RecordOptions { seconds: 4.0, lead: Duration::from_millis(600), beacon: Duration::from_millis(250) }
    }
}

/// One instance as recorded.
#[derive(Debug)]
pub struct Recorded {
    /// Its registry entry.
    pub entry: Entry,
    /// Its output latency, frames (from its `Ready`).
    pub output_latency: u32,
    /// Its sample rate.
    pub sample_rate: u32,
    /// Its loop length.
    pub loop_frames: u64,
    /// Round trip of the `Start` call.
    pub start_rtt: Duration,
    /// Its dry stem.
    pub dry: Option<Stem>,
    /// Its device output.
    pub out: Option<Stem>,
    /// Frames recorded twice and ignored (dry, out).
    pub duplicates: (u64, u64),
}

/// A master: a node with a registry entry.
pub struct Master {
    /// Its node.
    pub net: LiveNet,
    registry: Registry,
    origin: Instant,
    _entry: Registered,
    /// Its id.
    pub id: InstanceId,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Master {
    /// Starts a master on `registry`.
    pub fn start(key: Keypair, registry: &Path, net: &NetConfig) -> Result<Master, String> {
        let net = LiveNet::start(key, net)?;
        let registry = Registry::open(registry).map_err(|e| e.to_string())?;
        net.trust_local(registry.clone());
        let id = InstanceId(format!("master-{}", &InstanceId::fresh().0[3..]));
        let entry = registry
            .register(&Entry {
                instance: id.clone(),
                role: Role::Master,
                pid: std::process::id(),
                peer: net.me().to_string(),
                addrs: net.addrs(),
                project: None,
                output: Output::None,
                ports: vec![],
                output_latency: 0,
                sample_rate: 0,
                since_ms: now_ms(),
            })
            .map_err(|e| e.to_string())?;
        Ok(Master { net, registry, origin: Instant::now(), _entry: entry, id })
    }

    /// The session clock: this process's monotonic clock, ns.
    pub fn now_ns(&self) -> u64 {
        self.origin.elapsed().as_nanos() as u64
    }

    /// The running instances.
    pub fn instances(&self) -> Vec<Entry> {
        self.registry.list().into_iter().filter(|e| e.role == Role::Instance).collect()
    }

    /// Asks every instance in `entries` to take tempo `bpm` (a `Tempo` message; windows retime their project to it).
    pub fn set_tempo(&self, entries: &[Entry], bpm: f32) -> Result<(), String> {
        for e in entries {
            self.send(e, &Transport::Tempo { bpm, master_ns: self.now_ns() })?;
        }
        Ok(())
    }

    fn send(&self, e: &Entry, msg: &Transport) -> Result<Option<Transport>, String> {
        self.net.transport(&e.peer, &e.addrs, msg)
    }

    fn subscribe(&self, e: &Entry, stream: &str, rec: Arc<Mutex<Option<StemRecorder>>>, stop: Arc<AtomicBool>) {
        let node = self.net.node().clone();
        let peer: Option<PeerId> = e.peer.parse().ok();
        let addrs: Vec<Multiaddr> = e.addrs.iter().filter_map(|a| a.parse().ok()).collect();
        let id = StreamId::new(stream);
        self.net.spawn(async move {
            let Some(peer) = peer else { return };
            let sub = tokio::time::timeout(
                Duration::from_secs(5),
                weirdnet_audio_stream::net::Subscriber::connect(&node, peer, &addrs, &id, SubscribeOptions::default()),
            )
            .await;
            let Ok(Ok(mut sub)) = sub else { return };
            while !stop.load(Ordering::Relaxed) {
                let ev = match tokio::time::timeout(Duration::from_millis(100), sub.next()).await {
                    Ok(Some(ev)) => ev,
                    Ok(None) => break,
                    Err(_) => continue,
                };
                if let StreamEvent::Frame(f) = ev
                    && let Some(m) = marker_of(&f)
                {
                    let abs = u64::from(m.loop_index) * m.loop_frames + m.frame;
                    if let Some(r) = lock(&rec).as_mut() {
                        r.push(abs, &f.f32_samples());
                    }
                }
            }
        });
    }

    /// Prepares, starts, follows and records `entries` for `opts.seconds`, then stops them.
    pub fn record(&self, entries: &[Entry], project: &str, opts: &RecordOptions) -> Result<Vec<Recorded>, String> {
        let mut out = Vec::new();
        let stop = Arc::new(AtomicBool::new(false));
        let mut recs = Vec::new();
        for e in entries {
            let ready = self.send(e, &Transport::Prepare { project: project.into(), bpm: 0.0, master_ns: self.now_ns() })?;
            let Some(Transport::Ready { output_latency, sample_rate, loop_frames, .. }) = ready else {
                return Err(format!("{} did not say ready", e.instance));
            };
            let dry = Arc::new(Mutex::new(Some(StemRecorder::new(2, sample_rate))));
            let dev = Arc::new(Mutex::new(Some(StemRecorder::new(2, sample_rate))));
            self.subscribe(e, crate::along::DRY, dry.clone(), stop.clone());
            self.subscribe(e, crate::along::OUT, dev.clone(), stop.clone());
            recs.push((dry, dev));
            out.push(Recorded {
                entry: e.clone(),
                output_latency,
                sample_rate,
                loop_frames,
                start_rtt: Duration::ZERO,
                dry: None,
                out: None,
                duplicates: (0, 0),
            });
        }
        let at_ns = self.now_ns() + opts.lead.as_nanos() as u64;
        for r in out.iter_mut() {
            let t = Instant::now();
            self.send(&r.entry, &Transport::Start { at_ns, frame: 0, master_ns: self.now_ns() })?;
            r.start_rtt = t.elapsed();
        }
        let end = at_ns + (opts.seconds * 1e9) as u64;
        while self.now_ns() < end {
            std::thread::sleep(opts.beacon.min(Duration::from_nanos(end.saturating_sub(self.now_ns()))));
            for r in &out {
                let _ = self.send(&r.entry, &Transport::Beacon { master_ns: self.now_ns(), plan: Some((at_ns, 0)) });
            }
        }
        for r in &out {
            let _ = self.send(&r.entry, &Transport::Stop { at_ns: self.now_ns(), master_ns: self.now_ns() });
        }
        std::thread::sleep(Duration::from_millis(300));
        stop.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(150));
        for (r, (dry, dev)) in out.iter_mut().zip(recs) {
            let d = lock(&dry).take();
            let o = lock(&dev).take();
            r.duplicates = (d.as_ref().map_or(0, StemRecorder::duplicates), o.as_ref().map_or(0, StemRecorder::duplicates));
            r.dry = d.and_then(StemRecorder::finish);
            r.out = o.and_then(StemRecorder::finish);
        }
        Ok(out)
    }
}

/// The take of a recording: per instance its dry stem (latency 0: the dry tap is before the
/// device) and its device output with the latency the instance reported.
pub fn take_of(name: &str, recorded: &[Recorded]) -> Result<Take, String> {
    let rate = recorded.first().map(|r| r.sample_rate).ok_or("nothing recorded")?;
    let mut take = Take::new(name, rate);
    for r in recorded {
        let id = &r.entry.instance;
        let group = id.to_string();
        if let Some(s) = &r.dry {
            let lat = LatencyRecord { frames: 0, quality: LatencyQuality::Measured, how: "dry tap, before the device".into() };
            take.add(id.port("dry").as_str(), SourceKind::Stem, s.clone(), lat, Some(&group)).map_err(|e| e.to_string())?;
        }
        if let Some(s) = &r.out {
            let lat = LatencyRecord {
                frames: r.output_latency,
                quality: LatencyQuality::Reported,
                how: "the instance's reported output latency; the device-output stream is stamped where it is heard".into(),
            };
            take.add(id.port("out").as_str(), SourceKind::DeviceOutput, s.clone(), lat, Some(&group)).map_err(|e| e.to_string())?;
        }
    }
    Ok(take)
}
