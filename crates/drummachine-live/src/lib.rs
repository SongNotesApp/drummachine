//! The drum machine in a live session: host one (standalone host mode) or join one by link,
//! read-only as a member, with the host role moving to another member when the host leaves or is
//! lost. The session protocol is [`weirdnet_songnotes::live`]; this crate runs it on a
//! weirdnet-net node, carries the drum machine's project as the session state, and serves the
//! sounds the project uses to members (`/drummachine/sounds`).
//!
//! The window calls [`LiveNet::publish`] with its project while it hosts, and takes
//! [`Incoming`] from [`LiveNet::poll`]: events to show, and the host's project with the sounds it
//! needs while it follows.
#![forbid(unsafe_code)]

pub mod collab;
pub mod consent;
pub mod headless;
pub mod identity;
pub mod instance;
pub mod master;
pub mod suite;

/// Streaming lives in [`weirdnet_streaming`]; these are its modules under the names this crate has always used.
pub use weirdnet_streaming::transport as follow;
pub use weirdnet_streaming::{align, along, bus, clocked, listen, stage};

use bus::Ends;
use drummachine_core::Project;
use drummachine_core::content::ContentRef;
use listen::ListenStats;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Keypair, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{Access, Admitted, Client, ProtocolId, Service, ServiceError, SessionOptions};
use weirdnet_songnotes::live::service::{LiveService, authorizer, call, now_ms};
use weirdnet_songnotes::live::{Live, LiveEvent, LivePerson, PULL_MS};
use weirdnet_songnotes::{JoinLink, UserId};
use weirdnet_streaming::{Hub, Publisher, StreamId, StreamInfo, SubscribeOptions};

/// The app name members report.
pub const APP: &str = "drummachine";
/// The sounds protocol.
pub const SOUNDS_PROTOCOL: &str = "/drummachine/sounds";

/// The session state: the project, as JSON.
#[derive(Serialize, Deserialize)]
struct Wire {
    project: Project,
}

/// Encode a project as session state.
pub fn encode(project: &Project) -> Vec<u8> {
    serde_json::to_vec(&Wire { project: project.clone() }).unwrap_or_default()
}

/// Decode session state.
pub fn decode(state: &[u8]) -> Option<Project> {
    serde_json::from_slice::<Wire>(state).ok().map(|w| w.project)
}

/// The sounds a project uses.
pub fn sounds_of(project: &Project) -> Vec<ContentRef> {
    let mut v: Vec<ContentRef> = project.instruments.iter().map(|i| i.source).collect();
    v.sort();
    v.dedup();
    v
}

/// What the window should take in.
#[derive(Debug)]
pub enum Incoming {
    /// Something to show.
    Event(LiveEvent),
    /// The host's project and the bytes of every sound it uses, to follow.
    Project(Box<Project>, Vec<Vec<u8>>),
    /// A line for the log or the status bar.
    Note(String),
    /// A follow-transport message from one of your own local masters, and when it arrived.
    Transport(follow::Transport, std::time::Instant),
}

/// The follow-transport protocol.
pub const TRANSPORT_PROTOCOL: &str = "/drummachine/transport";

fn transport_protocol() -> ProtocolId {
    ProtocolId::new(TRANSPORT_PROTOCOL, 1).expect("a valid protocol id")
}

type Trust = Arc<Mutex<Option<instance::Registry>>>;

fn trusted(trust: &Trust, peer: &str) -> bool {
    lock(trust).as_ref().is_some_and(|r| r.trusts(peer))
}

/// Takes follow-transport messages from the user's own local instances (the registry), and
/// answers `Prepare` with the window's `Ready`.
struct TransportService {
    tx: Mutex<mpsc::Sender<Incoming>>,
    trust: Trust,
    ready: Arc<Mutex<Option<follow::Transport>>>,
}

impl Service for TransportService {
    type Request = follow::Transport;
    type Response = Option<follow::Transport>;

    fn access(&self, _: &follow::Transport) -> Access {
        Access::new("transport.follow")
    }

    async fn call(&self, who: Admitted, r: follow::Transport) -> Result<Option<follow::Transport>, ServiceError> {
        let at = std::time::Instant::now();
        let refuse = |c: &str| ServiceError::App { code: c.into(), message: c.into() };
        if !trusted(&self.trust, who.user.as_deref().unwrap_or_default()) {
            return Err(refuse("not-local"));
        }
        let answer = match r {
            follow::Transport::Prepare { .. } => Some(lock(&self.ready).clone().ok_or(refuse("not-ready"))?),
            _ => None,
        };
        let _ = lock(&self.tx).send(Incoming::Transport(r, at));
        Ok(answer)
    }
}

#[derive(Serialize, Deserialize)]
enum SoundReq {
    Get { id: String },
}

#[derive(Serialize, Deserialize)]
enum SoundResp {
    Bytes(Vec<u8>),
}

fn sounds_protocol() -> ProtocolId {
    ProtocolId::new(SOUNDS_PROTOCOL, 1).expect("a valid protocol id")
}

type Sounds = Arc<Mutex<HashMap<ContentRef, Vec<u8>>>>;

/// Serves the host's sounds to members of the session it hosts, and to nobody else.
struct SoundService {
    live: Arc<Mutex<Live>>,
    sounds: Sounds,
}

impl Service for SoundService {
    type Request = SoundReq;
    type Response = SoundResp;

    fn access(&self, _: &SoundReq) -> Access {
        Access::new("sounds.get")
    }

    async fn call(&self, who: Admitted, r: SoundReq) -> Result<SoundResp, ServiceError> {
        let refuse = |c: &str| ServiceError::App { code: c.into(), message: c.into() };
        let user = UserId::parse(who.user.as_deref().unwrap_or_default()).map_err(|_| refuse("unknown-peer"))?;
        {
            let live = lock(&self.live);
            if !live.is_host() || !live.people(0).iter().any(|p| p.user == user) {
                return Err(refuse("not-member"));
            }
        }
        let SoundReq::Get { id } = r;
        let id = ContentRef::from_hex(&id).ok_or(refuse("bad-id"))?;
        lock(&self.sounds).get(&id).cloned().map(SoundResp::Bytes).ok_or(refuse("unknown-sound"))
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Echo;
impl Handler<String, String> for Echo {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

/// Where the node listens and whether it looks for peers on the local network.
#[derive(Clone, Debug)]
pub struct NetConfig {
    /// Listen addresses (default all interfaces, TCP and QUIC, any port).
    pub listen: Vec<String>,
    /// Local peer discovery.
    pub discovery: bool,
}

impl Default for NetConfig {
    fn default() -> Self {
        NetConfig { listen: vec!["/ip4/0.0.0.0/tcp/0".into(), "/ip4/0.0.0.0/udp/0/quic-v1".into()], discovery: true }
    }
}

/// A play-along input: its stop switch, its statistics and whose it is.
type AlongSlot = (Arc<AtomicBool>, Arc<Mutex<along::AlongStats>>, String);

/// A live session on a weirdnet-net node, driven on its own runtime.
pub struct LiveNet {
    live: Arc<Mutex<Live>>,
    sounds: Sounds,
    node: Arc<Node<String, String>>,
    dialer: Arc<NetDialer<String, String>>,
    client: Client,
    rt: tokio::runtime::Runtime,
    rx: mpsc::Receiver<Incoming>,
    tx: mpsc::Sender<Incoming>,
    joined: Arc<AtomicBool>,
    hub: Arc<Hub>,
    ends: Option<Arc<Mutex<Ends>>>,
    stream_stop: Option<Arc<AtomicBool>>,
    publisher: Option<Publisher>,
    listen_stop: Option<Arc<AtomicBool>>,
    listen_stats: Arc<Mutex<ListenStats>>,
    dry_stop: Option<Arc<AtomicBool>>,
    last_loop: Arc<Mutex<along::LastLoop>>,
    along: [Option<AlongSlot>; bus::SLOTS],
    trust: Trust,
    ready: Arc<Mutex<Option<follow::Transport>>>,
    out_stop: Option<Arc<AtomicBool>>,
    _streams: weirdnet_streaming::net::Server,
    _server: Server,
}

impl LiveNet {
    /// Start a node with `key`.
    pub fn start(key: Keypair, cfg: &NetConfig) -> Result<LiveNet, String> {
        let rt =
            tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("drum-net").build().map_err(|e| e.to_string())?;
        let listen = cfg.listen.iter().map(|s| s.parse().map_err(|e| format!("listen {s}: {e}"))).collect::<Result<Vec<_>, _>>()?;
        let ncfg = NodeConfig {
            listen,
            discovery: DiscoveryMode::from_enabled(cfg.discovery),
            label: "songnotes-drummachine".into(),
            version: format!("songnotes-drummachine/{}", env!("CARGO_PKG_VERSION")),
            ..Default::default()
        };
        let _guard = rt.enter();
        let node = Arc::new(Node::start(&WEIRDNET, key.clone(), ncfg, Arc::new(Echo)).map_err(|e| e.to_string())?);
        let live = Arc::new(Mutex::new(Live::new(key, APP)));
        let sounds: Sounds = Arc::default();
        let (tx, rx) = mpsc::channel();
        let trust: Trust = Arc::default();
        let ready: Arc<Mutex<Option<follow::Transport>>> = Arc::default();
        let server = Server::builder(&node)
            .service(&weirdnet_songnotes::live::protocol(), Arc::new(LiveService(live.clone())), Arc::new(authorizer()), SessionOptions::default())
            .service(
                &sounds_protocol(),
                Arc::new(SoundService { live: live.clone(), sounds: sounds.clone() }),
                Arc::new(authorizer()),
                SessionOptions::default(),
            )
            .service(
                &transport_protocol(),
                Arc::new(TransportService { tx: Mutex::new(tx.clone()), trust: trust.clone(), ready: ready.clone() }),
                Arc::new(authorizer()),
                SessionOptions::default(),
            )
            .start()
            .map_err(|e| e.to_string())?;
        let hub = Arc::new(Hub::new());
        let auth_live = live.clone();
        let auth_trust = trust.clone();
        let auth = move |peer: &PeerId, _: &StreamId| {
            let l = lock(&auth_live);
            let p = peer.to_string();
            // the host serves its roster; a member serves the people in the host's last feed (record-along: dry streams both ways)
            // and the user's own local instances and masters (the registry) may take any stream
            if (l.active() && l.people(0).iter().any(|m| m.user.as_str() == p)) || trusted(&auth_trust, &p) {
                Ok(())
            } else {
                Err("not-member".to_string())
            }
        };
        let streams = weirdnet_streaming::net::serve(&node, hub.clone(), Arc::new(auth)).map_err(|e| e.to_string())?;
        let dialer = Arc::new(NetDialer::new(node.clone()));
        let client = Client::new(dialer.clone());
        drop(_guard);
        let net = LiveNet {
            live,
            sounds,
            node,
            dialer,
            client,
            rt,
            rx,
            tx,
            joined: Arc::default(),
            hub,
            ends: None,
            stream_stop: None,
            publisher: None,
            listen_stop: None,
            listen_stats: Arc::default(),
            dry_stop: None,
            last_loop: Arc::default(),
            along: Default::default(),
            trust,
            ready,
            out_stop: None,
            _streams: streams,
            _server: server,
        };
        net.drive();
        Ok(net)
    }

    /// The weirdnet-net node (to open other streams on it).
    pub fn node(&self) -> &Arc<Node<String, String>> {
        &self.node
    }

    /// Spawn a task on this node's runtime.
    pub fn spawn<F>(&self, f: F) -> tokio::task::JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.rt.spawn(f)
    }

    /// Run a future on this node's runtime.
    pub fn block_on<F: std::future::Future>(&self, f: F) -> F::Output {
        self.rt.block_on(f)
    }

    /// This node's user id.
    pub fn me(&self) -> UserId {
        lock(&self.live).me().clone()
    }

    /// Direct addresses (no relayed ones).
    pub fn addrs(&self) -> Vec<String> {
        self.node.reachable_addrs().into_iter().filter(|a| !a.contains("p2p-circuit")).collect()
    }

    fn hint(&self, peer: &UserId, addrs: &[String]) {
        hint(&self.dialer, peer, addrs);
    }

    /// Remember addresses to try for `peer` (a peer id).
    pub fn hint_peer(&self, peer: &str, addrs: &[String]) {
        if let Ok(u) = UserId::parse(peer) {
            hint(&self.dialer, &u, addrs);
        }
    }

    /// A client for other services on this node.
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// The session, to read it.
    pub fn with<T>(&self, f: impl FnOnce(&mut Live) -> T) -> T {
        f(&mut lock(&self.live))
    }

    /// Host a session for `project`, with `sounds` (each sound's bytes). Returns the link to share.
    pub fn host(&self, id: &str, project: &Project, sounds: Vec<Vec<u8>>, with_addrs: bool) -> Result<String, String> {
        let addrs = if with_addrs { self.addrs() } else { vec![] };
        let mut live = lock(&self.live);
        live.set_addrs(addrs);
        live.host(id, encode(project), now_ms()).map_err(|e| e.to_string())?;
        drop(live);
        self.put_sounds(sounds);
        let link = lock(&self.live).share_link(now_ms()).map_err(|e| e.to_string())?;
        Ok(link.to_string())
    }

    /// Join with a link's text.
    pub fn join(&self, link: &str) -> Result<(), String> {
        let link: JoinLink = link.parse().map_err(|e| format!("not a join link: {e}"))?;
        self.joined.store(true, Ordering::Relaxed);
        if let Some(h) = &link.host {
            self.hint(h, &link.addrs);
        }
        let addrs = self.addrs();
        let mut live = lock(&self.live);
        live.set_addrs(addrs);
        live.join(link, now_ms())
    }

    fn put_sounds(&self, sounds: Vec<Vec<u8>>) {
        let mut s = lock(&self.sounds);
        for b in sounds {
            s.entry(ContentRef::of(&b)).or_insert(b);
        }
    }

    /// As host: the current project. Sounds it uses that were not sent yet come from `sound`.
    /// Returns the revision, or `None` when not hosting.
    pub fn publish(&self, project: &Project, sound: impl Fn(&ContentRef) -> Option<Vec<u8>>) -> Option<u64> {
        let have: Vec<ContentRef> = sounds_of(project).into_iter().filter(|r| !lock(&self.sounds).contains_key(r)).collect();
        self.put_sounds(have.iter().filter_map(&sound).collect());
        lock(&self.live).publish(encode(project))
    }

    /// Whether this node hosts the session now.
    pub fn is_host(&self) -> bool {
        lock(&self.live).is_host()
    }

    /// Everyone in the session.
    pub fn people(&self) -> Vec<LivePerson> {
        lock(&self.live).people(now_ms())
    }

    /// As host: let a waiting person in.
    pub fn approve(&self, user: &UserId) -> Result<(), String> {
        let mut live = lock(&self.live);
        live.session_mut().ok_or("not hosting")?.approve(user, now_ms()).map_err(|e| e.to_string())
    }

    /// As host: remove a member (their next request is refused and their session ends).
    pub fn kick(&self, user: &UserId) -> Result<(), String> {
        let mut live = lock(&self.live);
        live.session_mut().ok_or("not hosting")?.kick(user, now_ms()).map_err(|e| e.to_string())
    }

    /// Leave: a host hands the session to the next member first. Waits up to two seconds.
    pub fn leave(&self) {
        let next = lock(&self.live).leave(now_ms());
        if let Some((to, req)) = next {
            let addrs = lock(&self.live).addrs_of(&to);
            self.hint(&to, &addrs);
            let client = self.client.clone();
            let r = self.rt.block_on(async move { tokio::time::timeout(Duration::from_secs(2), call(&client, &to, &req)).await });
            let _ = self.tx.send(Incoming::Note(match r {
                Ok(Ok(_)) => "live: left".into(),
                Ok(Err(e)) => format!("live: leaving: {e:?}"),
                Err(_) => "live: leaving: no answer".into(),
            }));
        }
    }

    /// What arrived since the last call.
    pub fn poll(&self) -> Vec<Incoming> {
        self.rx.try_iter().collect()
    }

    fn drive(&self) {
        let (live, client, dialer, tx, sounds, joined) =
            (self.live.clone(), self.client.clone(), self.dialer.clone(), self.tx.clone(), self.sounds.clone(), self.joined.clone());
        self.rt.spawn(async move {
            // sounds fetched from the host; served on if this node becomes host
            let mut fetched: HashMap<ContentRef, Vec<u8>> = HashMap::new();
            // a project whose sounds have not all arrived yet
            let mut pending: Option<Project> = None;
            let mut was_host = false;
            loop {
                tokio::time::sleep(Duration::from_millis(PULL_MS as u64)).await;
                let mut events = Vec::new();
                events.extend(lock(&live).tick(now_ms()));
                let next = lock(&live).next_call();
                if let Some((to, req)) = next {
                    let r = call(&client, &to, &req).await;
                    events.extend(lock(&live).on_answer(r, now_ms()));
                }
                // a handover sent to this node arrives as a request, not an answer
                let is_host = lock(&live).is_host();
                if is_host
                    && !was_host
                    && lock(&live).host_id().is_some()
                    && !events.contains(&LiveEvent::BecameHost)
                    && joined.load(Ordering::Relaxed)
                {
                    events.push(LiveEvent::BecameHost);
                }
                was_host = is_host;
                for e in events {
                    after_event(&live, &dialer, &e);
                    match &e {
                        LiveEvent::BecameHost => {
                            let mut s = lock(&sounds);
                            for (k, v) in fetched.drain() {
                                s.entry(k).or_insert(v);
                            }
                            pending = None;
                        }
                        LiveEvent::Updated(_) => {
                            let state = lock(&live).state().map(|(s, _)| s.to_vec());
                            match state.as_deref().and_then(decode) {
                                Some(p) => pending = Some(p),
                                None => {
                                    let _ = tx.send(Incoming::Note("live: the host sent a project this version cannot read".into()));
                                }
                            }
                        }
                        _ => {}
                    }
                    let _ = tx.send(Incoming::Event(e));
                }
                let Some(project) = pending.take() else { continue };
                let host = lock(&live).host_id().cloned();
                let mut missing = 0;
                for r in sounds_of(&project) {
                    if fetched.contains_key(&r) {
                        continue;
                    }
                    match fetch(&client, host.as_ref(), &r).await {
                        Some(b) => {
                            fetched.insert(r, b);
                        }
                        None => missing += 1,
                    }
                }
                if missing > 0 {
                    let _ = tx.send(Incoming::Note(format!("live: {missing} sounds not here yet; trying again")));
                    pending = Some(project);
                    continue;
                }
                let bytes = sounds_of(&project).iter().filter_map(|r| fetched.get(r).cloned()).collect();
                let _ = tx.send(Incoming::Project(Box::new(project), bytes));
            }
        });
    }
}

fn hint(dialer: &NetDialer<String, String>, peer: &UserId, addrs: &[String]) {
    let Ok(p) = peer.as_str().parse::<PeerId>() else { return };
    let addrs: Vec<_> = addrs.iter().filter_map(|a| a.parse().ok()).collect();
    if !addrs.is_empty() {
        dialer.hint(p, addrs);
    }
}

/// After a host change, dial the new host at the addresses it gave.
fn after_event(live: &Mutex<Live>, dialer: &NetDialer<String, String>, e: &LiveEvent) {
    if let LiveEvent::HostMoved(to) = e {
        let addrs = lock(live).addrs_of(to);
        hint(dialer, to, &addrs);
    }
}

async fn fetch(client: &Client, host: Option<&UserId>, r: &ContentRef) -> Option<Vec<u8>> {
    let host = host?;
    let s = client.session::<SoundReq, SoundResp>(host.as_str(), &sounds_protocol()).await.ok()?;
    match s.call(&SoundReq::Get { id: r.to_hex() }).await.ok()? {
        SoundResp::Bytes(b) if ContentRef::of(&b) == *r => Some(b),
        _ => None,
    }
}

/// Listen-along.
impl LiveNet {
    /// The audio side, from [`bus::wrap`]. Without it there is nothing to stream or play.
    pub fn set_bus(&mut self, ends: Ends) {
        self.ends = Some(Arc::new(Mutex::new(ends)));
    }

    /// As host: stream the master out to members. Returns the stream info.
    pub fn stream_on(&mut self) -> Result<StreamInfo, String> {
        if !self.is_host() {
            return Err("only the host streams".into());
        }
        let ends = self.ends.clone().ok_or("no audio output")?;
        self.stream_off();
        let (rate, ch) = {
            let e = lock(&ends);
            (e.sample_rate, e.channels)
        };
        let project = lock(&self.live).project().map(|p| p.to_string()).unwrap_or_default();
        let meta = listen::StreamMeta { app: APP.into(), class: "master".into(), project };
        let info = StreamInfo::pcm_f32(listen::MASTER, "Master out", rate, ch).with_meta(serde_json::to_vec(&meta).unwrap_or_default());
        let publisher = Publisher::new(info.clone());
        self.hub.publish(&publisher);
        let stop = Arc::new(AtomicBool::new(false));
        self.publisher = Some(publisher.clone());
        self.rt.spawn(listen::pump(ends, publisher, self.hub.clone(), stop.clone()));
        self.stream_stop = Some(stop);
        Ok(info)
    }

    /// Stop streaming; the take stays available as [`listen::TAKE`].
    pub fn stream_off(&mut self) {
        self.publisher = None;
        if let Some(s) = self.stream_stop.take() {
            s.store(true, Ordering::Relaxed);
        }
    }

    /// Whether the master out is being streamed.
    pub fn streaming(&self) -> bool {
        self.stream_stop.is_some()
    }

    /// Who listens now, as the publisher sees them (queue depth, drops).
    pub fn listeners(&self) -> Vec<weirdnet_streaming::ListenerInfo> {
        if !self.streaming() {
            return vec![];
        }
        self.publisher.as_ref().map(Publisher::listeners).unwrap_or_default()
    }

    /// As member: hear the host's master out (or its take from `start`, with [`listen::TAKE`]).
    pub fn listen_on(&mut self, stream: &str, start: weirdnet_streaming::Start) -> Result<(), String> {
        let ends = self.ends.clone().ok_or("no audio output")?;
        let host = lock(&self.live).host_id().cloned().ok_or("not in a session")?;
        if self.is_host() {
            return Err("the host hears itself".into());
        }
        self.listen_off();
        let addrs: Vec<weirdnet_net::Multiaddr> = lock(&self.live).addrs_of(&host).iter().filter_map(|a| a.parse().ok()).collect();
        let relayed = !addrs.is_empty() && addrs.iter().all(|a| a.to_string().contains("p2p-circuit"));
        let peer: PeerId = host.as_str().parse().map_err(|_| "bad host id")?;
        let node = self.node.clone();
        let id = StreamId::new(stream);
        let opts = SubscribeOptions { start, ..Default::default() };
        let sub = self
            .rt
            .block_on(async move {
                tokio::time::timeout(Duration::from_secs(5), weirdnet_streaming::net::Subscriber::connect(&node, peer, &addrs, &id, opts)).await
            })
            .map_err(|_| "no answer from the host".to_string())?
            .map_err(|e| e.to_string())?;
        *lock(&self.listen_stats) = ListenStats { relayed, ..Default::default() };
        let stop = Arc::new(AtomicBool::new(false));
        self.rt.spawn(listen::play(sub, ends, self.listen_stats.clone(), stop.clone()));
        self.listen_stop = Some(stop);
        Ok(())
    }

    /// Stop listening.
    pub fn listen_off(&mut self) {
        if let Some(s) = self.listen_stop.take() {
            s.store(true, Ordering::Relaxed);
        }
    }

    /// Whether listening is on.
    pub fn listening(&self) -> bool {
        self.listen_stop.is_some()
    }

    /// What the listener measured so far.
    pub fn listen_stats(&self) -> ListenStats {
        lock(&self.listen_stats).clone()
    }
}

/// Record-along.
impl LiveNet {
    fn stage_meta(&self, kind: stage::StageKind) -> Option<stage::StageStreamMeta> {
        let ends = self.ends.as_ref()?;
        let e = lock(ends);
        let g = along::grid(&e)?;
        let bar_secs = g.bar_frames() as f64 / f64::from(e.sample_rate);
        drop(e);
        // one lock at a time: a temporary guard in the tail expression would still be held by `self.me()`
        let project = lock(&self.live).project().map(|p| p.to_string()).unwrap_or_default();
        let me = self.me().to_string();
        Some(stage::StageStreamMeta {
            app: APP.into(),
            project,
            tempo_bpm: 4.0 * 60.0 / bar_secs,
            beats_per_bar: 4,
            loop_bars: g.loop_bars,
            loop_ticks: g.loop_ticks,
            kind,
            lineage: vec![me],
            start_tick: None,
        })
    }

    /// Stream your own voices, stamped with loop positions (stream [`along::DRY`]).
    pub fn dry_on(&mut self) -> Result<(), String> {
        let ends = self.ends.clone().ok_or("no audio output")?;
        self.dry_off();
        let meta = self.stage_meta(stage::StageKind::Dry).ok_or("no loop yet")?;
        let (rate, ch) = {
            let e = lock(&ends);
            (e.sample_rate, e.channels)
        };
        let info = StreamInfo::pcm_f32(along::DRY, "Dry out", rate, ch).with_meta(serde_json::to_vec(&meta).unwrap_or_default());
        let publisher = Publisher::new(info);
        self.hub.publish(&publisher);
        let stop = Arc::new(AtomicBool::new(false));
        self.rt.spawn(along::pump_dry(ends, publisher, self.last_loop.clone(), stop.clone()));
        self.dry_stop = Some(stop);
        Ok(())
    }

    pub fn dry_off(&mut self) {
        if let Some(s) = self.dry_stop.take() {
            s.store(true, Ordering::Relaxed);
            self.hub.remove(&StreamId::new(along::DRY));
        }
    }

    pub fn dry_streaming(&self) -> bool {
        self.dry_stop.is_some()
    }

    /// Publish your last loop of dry audio as the stamped recorded take [`along::DRY_TAKE`]. Returns its length in frames.
    pub fn publish_take(&self) -> Result<u64, String> {
        let ends = self.ends.as_ref().ok_or("no audio output")?;
        let meta = self.stage_meta(stage::StageKind::Dry).ok_or("no loop yet")?;
        let e = lock(ends);
        along::publish_take(&self.hub, &e, &lock(&self.last_loop), meta)
    }

    /// Play `user`'s take (`Mode::Recorded`, stream [`along::DRY_TAKE`]) or live dry stream (other modes) aligned to your loop.
    /// Returns the slot. Recording what you hear with their audio in it needs [`consent::may_record`].
    pub fn play_along(&mut self, user: &UserId, mode: align::Mode) -> Result<usize, String> {
        let ends = self.ends.clone().ok_or("no audio output")?;
        if user == &self.me() {
            return Err("that is you".into());
        }
        let slot = self.along.iter().position(Option::is_none).ok_or("every input slot is in use")?;
        let addrs: Vec<weirdnet_net::Multiaddr> = lock(&self.live).addrs_of(user).iter().filter_map(|a| a.parse().ok()).collect();
        let peer: PeerId = user.as_str().parse().map_err(|_| "bad id")?;
        let (id, start) = match mode {
            align::Mode::Recorded => (along::DRY_TAKE, weirdnet_streaming::Start::FromStart),
            _ => (along::DRY, weirdnet_streaming::Start::Live),
        };
        let node = self.node.clone();
        let sid = StreamId::new(id);
        let opts = SubscribeOptions { start, ..Default::default() };
        let sub = self
            .rt
            .block_on(async move {
                tokio::time::timeout(Duration::from_secs(5), weirdnet_streaming::net::Subscriber::connect(&node, peer, &addrs, &sid, opts)).await
            })
            .map_err(|_| "no answer".to_string())?
            .map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let stats: Arc<Mutex<along::AlongStats>> = Arc::default();
        self.rt.spawn(along::play_along(sub, slot, mode, ends, stats.clone(), stop.clone()));
        self.along[slot] = Some((stop, stats, user.to_string()));
        Ok(slot)
    }

    /// Stop playing a slot.
    pub fn stop_along(&mut self, slot: usize) {
        if let Some((s, _, _)) = self.along.get_mut(slot).and_then(Option::take) {
            s.store(true, Ordering::Relaxed);
        }
    }

    /// The play-along slots: who, and what was measured.
    pub fn along(&self) -> Vec<(usize, String, along::AlongStats)> {
        self.along.iter().enumerate().filter_map(|(i, a)| a.as_ref().map(|(_, s, u)| (i, u.clone(), lock(s).clone()))).collect()
    }

    /// The input slot's gain and mute.
    pub fn set_along_gain(&self, slot: usize, gain: f32, mute: bool) {
        if let Some(e) = &self.ends {
            let _ = lock(e).input.push(bus::Input::Gain { slot, gain, mute });
        }
    }
}

/// Several local instances (P6e): registry trust, follow-transport and the device-output tap.
impl LiveNet {
    /// Trust the user's own local instances and masters listed in `registry`: they may send
    /// follow-transport messages and take any stream.
    pub fn trust_local(&self, registry: instance::Registry) {
        *lock(&self.trust) = Some(registry);
    }

    /// What to answer a master's `Prepare` with (a [`follow::Transport::Ready`]).
    pub fn set_ready(&self, ready: follow::Transport) {
        *lock(&self.ready) = Some(ready);
    }

    /// Send a follow-transport message to a local instance at `addrs`; returns its answer.
    pub fn transport(&self, peer: &str, addrs: &[String], msg: &follow::Transport) -> Result<Option<follow::Transport>, String> {
        let user = UserId::parse(peer).map_err(|_| "bad peer id".to_string())?;
        self.hint(&user, addrs);
        let client = self.client.clone();
        let peer = peer.to_string();
        self.rt.block_on(async move {
            tokio::time::timeout(Duration::from_secs(5), async {
                let s =
                    client.session::<follow::Transport, Option<follow::Transport>>(&peer, &transport_protocol()).await.map_err(|e| e.to_string())?;
                s.call(msg).await.map_err(|e| e.to_string())
            })
            .await
            .map_err(|_| "no answer".to_string())?
        })
    }

    /// Stream what the device plays, stamped with loop positions (stream [`along::OUT`]).
    pub fn out_on(&mut self) -> Result<(), String> {
        let ends = self.ends.clone().ok_or("no audio output")?;
        self.out_off();
        let meta = self.stage_meta(stage::StageKind::Mix).ok_or("no loop yet")?;
        let (rate, ch) = {
            let e = lock(&ends);
            (e.sample_rate, e.channels)
        };
        let info = StreamInfo::pcm_f32(along::OUT, "Device out", rate, ch).with_meta(serde_json::to_vec(&meta).unwrap_or_default());
        let publisher = Publisher::new(info);
        self.hub.publish(&publisher);
        let stop = Arc::new(AtomicBool::new(false));
        self.rt.spawn(along::pump_tap(ends, along::Tap::Out, publisher, None, stop.clone()));
        self.out_stop = Some(stop);
        Ok(())
    }

    /// Stop the device-output stream.
    pub fn out_off(&mut self) {
        if let Some(s) = self.out_stop.take() {
            s.store(true, Ordering::Relaxed);
            self.hub.remove(&StreamId::new(along::OUT));
        }
    }

    /// Whether the device output is streamed.
    pub fn out_streaming(&self) -> bool {
        self.out_stop.is_some()
    }
}
