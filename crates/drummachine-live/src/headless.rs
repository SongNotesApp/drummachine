//! Following a master's transport with a drum machine engine (P6e): [`FollowRun`] is what a
//! window (or a headless instance) calls every few milliseconds, and [`Headless`] is a whole
//! instance with no window: the starter project on a [`Clocked`] sink, a node, a registry entry
//! and the dry and device-output streams.
use crate::bus::{self, Shared};
use crate::clocked::Clocked;
use crate::follow::{Action, Follower, Observed, Transport, Unwrap};
use crate::instance::{Entry, InstanceId, Output, Registered, Registry, Role};
use crate::{Incoming, LiveNet, NetConfig};
use drummachine_core::Live;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use weirdnet_audio_engine::{EngineOptions, SinkConfig};
use weirdnet_net::Keypair;

/// Posts the engine's transport to the bus, following a master when there is a plan.
#[derive(Debug, Default)]
pub struct FollowRun {
    /// The follower.
    pub follower: Follower,
    unwrap: Unwrap,
    /// Whether a master has spoken to this instance.
    pub following: bool,
}

/// Local engine time of something that happened at `at`.
pub fn engine_ns_of(live: &Live, at: Instant) -> u64 {
    live.engine().now_ns().saturating_sub(at.elapsed().as_nanos() as u64)
}

/// Tells the engine what an action asks. A tempo change is returned for the window to make (it
/// changes the project).
pub fn apply(live: &Live, a: Action) -> Option<f32> {
    match a {
        Action::Start(f) => live.play_from(f),
        Action::Stop => live.pause(),
        Action::Locate(f) => live.locate(f),
        Action::Tempo(bpm) => return Some(bpm),
    }
    None
}

impl FollowRun {
    /// A run that relocates when off by more than `tolerance` frames.
    pub fn new(tolerance: u64) -> Self {
        FollowRun { follower: Follower::new(tolerance), ..Default::default() }
    }

    /// Takes a transport message that arrived at `at`; returns a tempo to set, if any.
    pub fn on_message(&mut self, live: &Live, msg: &Transport, at: Instant) -> Option<f32> {
        self.following = true;
        let a = self.follower.on_message(msg, engine_ns_of(live, at))?;
        apply(live, a)
    }

    /// Posts the transport to `shared` and follows the plan; returns what it did.
    pub fn tick(&mut self, live: &Live, shared: Option<&Shared>) -> Option<Action> {
        let t = live.timing();
        let now = live.engine().now_ns();
        let (loop_frames, loop_ticks) = live.loop_size();
        let abs = if self.following && t.playing {
            self.follower.abs_of(t.transport_frame, t.callback_ns, t.sample_rate, loop_frames).unwrap_or(t.transport_frame)
        } else {
            self.unwrap.abs(t.transport_frame, t.playing, loop_frames)
        };
        if let Some(s) = shared {
            let beats = (loop_ticks / u64::from(drummachine_core::time::TICKS_PER_BEAT)).max(1);
            let bars = (beats / 4).max(1);
            s.set_transport(t.output_frame, abs, t.playing, loop_frames, loop_frames / bars, loop_ticks);
        }
        if !self.following || t.callbacks == 0 {
            return None;
        }
        let o = Observed {
            now_ns: now,
            callback_ns: t.callback_ns,
            output_frame: t.output_frame,
            transport_frame: t.transport_frame,
            playing: t.playing,
            block_frames: t.block_frames,
            sample_rate: t.sample_rate,
            loop_frames,
        };
        let a = self.follower.step_with(&o, live.event_frames())?;
        apply(live, a);
        Some(a)
    }
}

/// How to start a headless instance.
#[derive(Clone, Debug)]
pub struct HeadlessOptions {
    /// Its id.
    pub instance: InstanceId,
    /// The registry folder.
    pub registry: std::path::PathBuf,
    /// Block size, frames.
    pub block: u32,
    /// Injected device-clock drift, parts per million.
    pub drift_ppm: f64,
    /// Injected (or reported) output latency, frames.
    pub output_latency: u32,
    /// Sample rate.
    pub sample_rate: u32,
    /// Where the node listens.
    pub net: NetConfig,
}

impl HeadlessOptions {
    /// Defaults: 48 kHz, 256-frame blocks, no drift or latency, loopback TCP, no discovery.
    pub fn new(instance: InstanceId, registry: &Path) -> Self {
        HeadlessOptions {
            instance,
            registry: registry.to_path_buf(),
            block: 256,
            drift_ppm: 0.0,
            output_latency: 0,
            sample_rate: 48_000,
            net: NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false },
        }
    }
}

/// A drum machine instance with no window and no device.
pub struct Headless {
    /// Its id.
    pub id: InstanceId,
    /// The engine's control half.
    pub live: Live,
    /// Its node.
    pub net: LiveNet,
    /// The follower.
    pub run: FollowRun,
    shared: Arc<Shared>,
    /// The clocked sink.
    pub sink: Clocked,
    _entry: Registered,
    dry_started: bool,
}

impl Headless {
    /// Starts it: the starter project, the clocked sink, the node, the registry entry.
    pub fn start(opts: &HeadlessOptions, key: Keypair) -> Result<Headless, String> {
        let mut store = drummachine_core::MemoryStore::new();
        let project = drummachine_core::starter::starter_project(&mut store).map_err(|e| e.to_string())?;
        let config = SinkConfig::new(opts.sample_rate, 2).with_buffer_frames(opts.block);
        let (mut live, audio) = Live::new(config, EngineOptions::default()).map_err(|e| e.to_string())?;
        live.set_project(&project, &store, &weirdnet_audio_plugin::Registry::with_builtins()).map_err(|e| e.to_string())?;
        let (render, ends) = bus::wrap(audio.into_render(), opts.sample_rate, 2);
        let shared = ends.shared.clone();
        shared.out_latency.store(u64::from(opts.output_latency), std::sync::atomic::Ordering::Relaxed);
        let sink = Clocked::start(render, opts.sample_rate, 2, opts.block, opts.drift_ppm);
        let mut net = LiveNet::start(key, &opts.net)?;
        net.set_bus(ends);
        let registry = Registry::open(&opts.registry).map_err(|e| e.to_string())?;
        net.trust_local(registry.clone());
        let (loop_frames, _) = live.loop_size();
        net.set_ready(Transport::Ready {
            instance: opts.instance.to_string(),
            output_latency: opts.output_latency,
            sample_rate: opts.sample_rate,
            loop_frames,
        });
        let entry = registry
            .register(&Entry {
                instance: opts.instance.clone(),
                role: Role::Instance,
                pid: std::process::id(),
                peer: net.me().to_string(),
                addrs: net.addrs(),
                project: Some(project.name.clone()),
                output: Output::None,
                ports: vec![opts.instance.port("dry").to_string(), opts.instance.port("out").to_string()],
                output_latency: opts.output_latency,
                sample_rate: opts.sample_rate,
                since_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
            })
            .map_err(|e| e.to_string())?;
        let mut h = Headless {
            id: opts.instance.clone(),
            live,
            net,
            run: FollowRun::new(u64::from(opts.block) / 2),
            shared,
            sink,
            _entry: entry,
            dry_started: false,
        };
        h.run.tick(&h.live, Some(&h.shared));
        Ok(h)
    }

    /// One step (call every few milliseconds): take transport messages, follow, keep the
    /// streams on. Returns lines for a log.
    pub fn step(&mut self) -> Vec<String> {
        let mut log = Vec::new();
        for inc in self.net.poll() {
            match inc {
                Incoming::Transport(m, at) => {
                    if !matches!(m, Transport::Beacon { .. }) {
                        log.push(format!("transport {m:?}"));
                    }
                    if let Some(bpm) = self.run.on_message(&self.live, &m, at) {
                        log.push(format!("tempo {bpm} asked (the headless instance keeps its project)"));
                    }
                }
                Incoming::Note(n) => log.push(n),
                _ => {}
            }
        }
        if let Some(a) = self.run.tick(&self.live, Some(&self.shared)) {
            log.push(format!("follow {a:?} (error {} frames)", self.run.follower.last_error));
        }
        if !self.dry_started {
            match (self.net.dry_on(), self.net.out_on()) {
                (Ok(()), Ok(())) => self.dry_started = true,
                (a, b) => log.push(format!("streams not yet: {a:?} {b:?}")),
            }
        }
        log
    }

    /// The bus counters.
    pub fn shared(&self) -> &Shared {
        &self.shared
    }
}
