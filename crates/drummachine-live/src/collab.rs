//! The drum machine as a stage app of a collab-managed project (C5). The collab app on this
//! machine owns the collaboration controls; the drum machine only reads where you stand:
//!
//! - every [`RE_AUTH_MS`] it asks the collab app (found in the owner-only local registry) for the
//!   fresh view of the project and the host's certificate, and the collab app reports the drum
//!   machine's presence to the host;
//! - each action is gated by [`Stage::gate`]: from the fresh view while the collab app answers,
//!   from the stored certificate until it expires when it does not (the collab app closed), and
//!   locked otherwise;
//! - Open in Collab asks the running collab app to open a panel, else starts `collab <link>`,
//!   else hands the link back to copy.
//!
//! There is no call here that changes a role, a link or a grant: the local channel has none.
//!
//! CA: once the collab app has answered, the drum machine also follows the session transport the
//! host's collab app serves (every [`SYNC_MS`], on the clock given to [`CollabMode::set_clock`]),
//! asks the host to start or stop it ([`CollabMode::control`], allowed by `transport.control`), and
//! keeps who may `route.connect` to its audio in a [`PeerGate`] (every [`RE_AUTH_MS`]) for a
//! stream authoriser ([`CollabMode::listeners`]).
use crate::LiveNet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use weirdnet_songnotes::local::{self, COLLAB_APP, Entry, LocalView, Registry};
use weirdnet_songnotes::perm::ROUTE_CONNECT;
use weirdnet_songnotes::service::PeerRight;
use weirdnet_songnotes::service::RE_AUTH_MS;
use weirdnet_songnotes::stage::PeerGate;
use weirdnet_songnotes::stage::{Gate, Source, Stage, StripEntry, default_store};
use weirdnet_songnotes::transport::{Control, Plan, SYNC_MS, TransportFollower};
use weirdnet_songnotes::{Activity, DeepLink, Panel, ProjectId, UserId};

/// The drum machine's name to the collab app and the host.
pub const APP: &str = "drummachine";

/// What Open in Collab did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    /// The running collab app opened the panel.
    Asked,
    /// The collab app was started with the link.
    Launched,
    /// Neither worked: here is the link to copy.
    Copy(String),
}

type Pending = tokio::task::JoinHandle<Result<LocalView, String>>;
type Task<T> = Option<tokio::task::JoinHandle<Result<T, String>>>;

/// A clock for the transport follower (ns); the engine's, so the plan lands on the engine's timeline.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

fn reason(e: weirdnet_service::ServiceError) -> String {
    match e {
        weirdnet_service::ServiceError::Refused { reason } => reason,
        weirdnet_service::ServiceError::App { code, .. } => code,
        other => other.to_string(),
    }
}

/// The session transport and the listener gate (CA).
struct Suite {
    host: Option<(String, Vec<String>)>,
    clock: Option<Clock>,
    follower: Arc<Mutex<TransportFollower>>,
    syncing: Task<bool>,
    sync_ms: i64,
    controlling: Task<Plan>,
    listeners: Arc<Mutex<PeerGate>>,
    peers: Task<Vec<PeerRight>>,
    peers_ms: i64,
    error: Option<String>,
}

impl Default for Suite {
    fn default() -> Self {
        Suite {
            host: None,
            clock: None,
            follower: Arc::new(Mutex::new(TransportFollower::new())),
            syncing: None,
            sync_ms: i64::MIN / 2,
            controlling: None,
            listeners: Arc::new(Mutex::new(PeerGate::new(ROUTE_CONNECT))),
            peers: None,
            peers_ms: i64::MIN / 2,
            error: None,
        }
    }
}

/// The drum machine's side of a collab-managed project.
pub struct CollabMode {
    project: ProjectId,
    stage: Option<Stage>,
    store: Option<PathBuf>,
    registry: Option<Registry>,
    pending: Option<Pending>,
    status: Option<tokio::task::JoinHandle<()>>,
    asked_ms: i64,
    pushed: String,
    error: Option<String>,
    talk: Option<tokio::task::JoinHandle<bool>>,
    talk_ms: i64,
    talking: bool,
    suite: Suite,
    _entry: Option<local::Registered>,
}

/// How often the drum machine asks whether someone talks (for ducking).
pub const TALK_POLL_MS: i64 = 100;

fn now_ms() -> i64 {
    weirdnet_songnotes::live::service::now_ms()
}

impl CollabMode {
    /// Collab mode for `project` (a project id, or a `weirdnet-songnotes://collab/<project>/…`
    /// link). The stored certificate, if any, decides until the collab app answers. `store` is
    /// the certificate file (default `songnotes/drummachine/stage.json` under the data folder).
    pub fn new(project: &str, store: Option<PathBuf>) -> Result<CollabMode, String> {
        CollabMode::with_registry(project, store, Registry::open(&Registry::default_dir()).ok())
    }

    /// [`CollabMode::new`] with the local registry given (`None`: no collab app is found).
    pub fn with_registry(project: &str, store: Option<PathBuf>, registry: Option<Registry>) -> Result<CollabMode, String> {
        let project = match project.parse::<DeepLink>() {
            Ok(l) => l.project,
            Err(_) if !project.is_empty() && !project.contains("://") => ProjectId::new(project),
            Err(e) => return Err(format!("not a project id or collab link: {e}")),
        };
        let store = store.or_else(|| default_store(APP));
        let stage = store.as_deref().and_then(|p| Stage::restore(APP, &project, p, now_ms()));
        Ok(CollabMode {
            project,
            stage,
            store,
            registry,
            pending: None,
            status: None,
            asked_ms: i64::MIN / 2,
            pushed: String::new(),
            error: None,
            talk: None,
            talk_ms: i64::MIN / 2,
            talking: false,
            suite: Suite::default(),
            _entry: None,
        })
    }

    /// The project.
    pub fn project(&self) -> &ProjectId {
        &self.project
    }

    /// List this drum machine in the local registry so the collab app answers it.
    pub fn register(&mut self, net: &LiveNet) -> Result<(), String> {
        let reg = self.registry.as_ref().ok_or("no local registry")?;
        let entry = Entry {
            instance: format!("{APP}-{}", std::process::id()),
            app: APP.into(),
            pid: std::process::id(),
            peer: net.me().to_string(),
            addrs: net.addrs(),
            since_ms: now_ms().max(0) as u64,
        };
        self._entry = Some(reg.register(&entry).map_err(|e| e.to_string())?);
        Ok(())
    }

    fn collab(&self) -> Option<Entry> {
        self.registry.as_ref()?.of_app(COLLAB_APP).into_iter().max_by_key(|e| e.since_ms)
    }

    /// The poll: take an answer that arrived, and ask again every [`RE_AUTH_MS`]. Returns
    /// whether what the window shows may have changed.
    pub fn tick(&mut self, net: &LiveNet) -> bool {
        let now = now_ms();
        let mut changed = false;
        if self.pending.as_ref().is_some_and(|h| h.is_finished()) {
            let h = self.pending.take().expect("pending");
            let r = net.block_on(h).map_err(|e| e.to_string()).and_then(|r| r);
            changed = true;
            match r {
                Ok(v) => {
                    self.take(v, now);
                    self.push_status(net, now);
                }
                Err(e) => {
                    if let Some(s) = &mut self.stage {
                        s.lost_host();
                    }
                    self.error = Some(e);
                }
            }
        }
        self.poll_talking(net, now);
        changed |= self.poll_suite(net, now);
        if self.pending.is_none() && now - self.asked_ms >= RE_AUTH_MS {
            self.asked_ms = now;
            match self.collab() {
                Some(e) => {
                    let client = net.client().clone();
                    net.hint_peer(&e.peer, &e.addrs);
                    let project = self.project.to_string();
                    self.pending = Some(net.spawn(async move {
                        local::view_from(&client, &e, &project, APP, Activity::Active).await.map_err(|e| match e {
                            weirdnet_service::ServiceError::Refused { reason } => reason,
                            other => other.to_string(),
                        })
                    }));
                }
                None => {
                    if let Some(s) = &mut self.stage {
                        s.lost_host();
                    }
                    changed |= self.error.as_deref() != Some("the collab app is not running");
                    self.error = Some("the collab app is not running".into());
                }
            }
            changed |= self.push_status(net, now);
        }
        changed
    }

    fn poll_talking(&mut self, net: &LiveNet, now: i64) {
        if self.talk.as_ref().is_some_and(|h| h.is_finished()) {
            let h = self.talk.take().expect("talk");
            self.talking = net.block_on(h).unwrap_or(false);
        }
        if self.talk.is_none() && now - self.talk_ms >= TALK_POLL_MS {
            self.talk_ms = now;
            match self.collab() {
                Some(e) => {
                    let (client, project) = (net.client().clone(), self.project.to_string());
                    self.talk = Some(net.spawn(async move { local::talking(&client, &e, &project).await.unwrap_or(false) }));
                }
                None => self.talking = false,
            }
        }
    }

    /// Whether talkback is audible on this machine now (the collab app says), for ducking.
    pub fn talking(&self) -> bool {
        self.talking
    }

    fn poll_suite(&mut self, net: &LiveNet, now: i64) -> bool {
        let mut changed = false;
        let s = &mut self.suite;
        if s.syncing.as_ref().is_some_and(|h| h.is_finished()) {
            let r = net.block_on(s.syncing.take().expect("syncing")).map_err(|e| e.to_string()).and_then(|r| r);
            match r {
                Ok(plan_changed) => {
                    changed |= plan_changed || s.error.is_some();
                    s.error = None;
                }
                Err(e) => {
                    changed |= s.error.as_deref() != Some(e.as_str());
                    s.error = Some(format!("session transport: {e}"));
                }
            }
        }
        if s.controlling.as_ref().is_some_and(|h| h.is_finished()) {
            let r = net.block_on(s.controlling.take().expect("controlling")).map_err(|e| e.to_string()).and_then(|r| r);
            if let Err(e) = r {
                s.error = Some(format!("the host did not start or stop: {e}"));
            }
            changed = true;
        }
        if s.peers.as_ref().is_some_and(|h| h.is_finished()) {
            match net.block_on(s.peers.take().expect("peers")).map_err(|e| e.to_string()).and_then(|r| r) {
                Ok(rows) => s.listeners.lock().unwrap_or_else(|e| e.into_inner()).apply(&rows, now),
                Err(e) => {
                    // the gate keeps its last answer until that is too old; try again sooner
                    s.peers_ms = now - RE_AUTH_MS + 1000;
                    s.error = Some(format!("who may listen: {e}"));
                    changed = true;
                }
            }
        }
        if let (Some((host, addrs)), Some(clock)) = (s.host.clone(), s.clock.clone())
            && s.syncing.is_none()
            && now - s.sync_ms >= SYNC_MS as i64
        {
            s.sync_ms = now;
            net.hint_peer(&host, &addrs);
            let (client, f) = (net.client().clone(), s.follower.clone());
            s.syncing =
                Some(net.spawn(async move { weirdnet_songnotes::transport::service::sync(&client, &host, &f, &*clock).await.map_err(reason) }));
        }
        if s.peers.is_none()
            && now - s.peers_ms >= RE_AUTH_MS
            && let Some(e) = self.registry.as_ref().and_then(|r| r.of_app(COLLAB_APP).into_iter().max_by_key(|e| e.since_ms))
        {
            s.peers_ms = now;
            net.hint_peer(&e.peer, &e.addrs);
            let (client, project) = (net.client().clone(), self.project.to_string());
            s.peers = Some(net.spawn(async move { local::peers_from(&client, &e, &project, ROUTE_CONNECT).await.map_err(reason) }));
        }
        changed
    }

    /// Follow the session transport on `clock` (the engine's: see `SuiteFollow::engine_clock`).
    pub fn set_clock(&mut self, clock: Clock) {
        self.suite.clock = Some(clock);
    }

    /// The session transport as last synced (None until the host answered).
    pub fn follower(&self) -> std::sync::MutexGuard<'_, TransportFollower> {
        self.suite.follower.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether the session transport is known (the host's collab app answered a sync).
    pub fn has_session(&self) -> bool {
        self.follower().plan().is_some()
    }

    /// Why the session transport is not followed or did not do what was asked, if so.
    pub fn session_error(&self) -> Option<&str> {
        self.suite.error.as_deref()
    }

    /// Ask the host to start, stop or retime the session (it needs `transport.control`). The answer arrives on a tick.
    pub fn control(&mut self, net: &LiveNet, c: Control) -> Result<(), String> {
        let (host, addrs) = self.suite.host.clone().ok_or("the host is not known yet")?;
        if let Gate::Locked { why, .. } = self.gate(weirdnet_songnotes::perm::TRANSPORT_CONTROL) {
            return Err(why.join("; "));
        }
        net.hint_peer(&host, &addrs);
        let (client, f) = (net.client().clone(), self.suite.follower.clone());
        self.suite.controlling =
            Some(net.spawn(async move { weirdnet_songnotes::transport::service::control(&client, &host, &f, c).await.map_err(reason) }));
        Ok(())
    }

    /// Who may `route.connect` to this drum machine's audio, as the host last said: give it to a stream authoriser.
    pub fn listeners(&self) -> Arc<Mutex<PeerGate>> {
        self.suite.listeners.clone()
    }

    fn take(&mut self, v: LocalView, now: i64) {
        if !v.host_addrs.is_empty() || self.suite.host.is_none() {
            self.suite.host = Some((v.view.host.to_string(), v.host_addrs.clone()));
        }
        let fresh = || Stage::new(APP, v.me.clone(), self.project.clone(), v.view.host.clone());
        let mut stage = match self.stage.take() {
            Some(s) if s.host() == &v.view.host && s.cert().is_none_or(|c| c.user == v.me) => s,
            _ => fresh(),
        };
        stage.apply_view(v.view, now);
        if let Some(c) = v.cert
            && stage.apply_cert(c, now).is_ok()
            && let Some(p) = &self.store
        {
            let _ = stage.save(p);
        }
        self.stage = Some(stage);
        self.error = None;
    }

    fn push_status(&mut self, net: &LiveNet, now: i64) -> bool {
        let line = self.status_line(now);
        if line == self.pushed || self.status.as_ref().is_some_and(|h| !h.is_finished()) {
            return false;
        }
        let Some(e) = self.collab() else { return false };
        self.pushed = line.clone();
        let (client, project) = (net.client().clone(), self.project.to_string());
        self.status = Some(net.spawn(async move {
            let _ = local::push_status(&client, &e, APP, &project, &line).await;
        }));
        false
    }

    /// Whether `permission` is allowed now, and if not, why and where to go.
    pub fn gate(&self, permission: &str) -> Gate {
        let now = now_ms();
        match &self.stage {
            Some(s) => s.gate(permission, now, short_name),
            None => Gate::Locked {
                why: vec![self.error.clone().unwrap_or_else(|| "asking the collab app".into()), "no stored certificate for this project".into()],
                open: DeepLink { project: self.project.clone(), panel: Panel::Collab },
            },
        }
    }

    /// Where the answers come from now.
    pub fn source(&self) -> Source {
        self.stage.as_ref().map(|s| s.source(now_ms())).unwrap_or(Source::None)
    }

    /// The people for the strip, you first.
    pub fn strip(&self) -> Vec<StripEntry> {
        self.stage.as_ref().map(|s| s.strip(now_ms())).unwrap_or_default()
    }

    /// The strip's line: your role and where the answers come from (and why the collab app is
    /// not answering, when it is not).
    pub fn status_line(&self, now: i64) -> String {
        let base = match &self.stage {
            Some(s) => s.status_line(now),
            None => "not checked yet".into(),
        };
        match &self.error {
            Some(e) => format!("{base} ({e})"),
            None => base,
        }
    }

    /// Open `panel` of this project in the collab app: ask the running one, else start
    /// `$DRUMMACHINE_COLLAB` (default `collab` on the PATH) with the link, else return it.
    pub fn open(&self, net: &LiveNet, panel: Panel) -> Opened {
        let link = DeepLink { project: self.project.clone(), panel }.to_string();
        if let Some(e) = self.collab() {
            let client = net.client().clone();
            net.hint_peer(&e.peer, &e.addrs);
            let l = link.clone();
            let r = net.block_on(async move {
                tokio::time::timeout(std::time::Duration::from_secs(3), local::open_in(&client, &e, &l))
                    .await
                    .map_err(|_| ())
                    .and_then(|r| r.map_err(|_| ()))
            });
            if r == Ok(local::Resp::Done) {
                return Opened::Asked;
            }
        }
        let bin = std::env::var_os("DRUMMACHINE_COLLAB").unwrap_or_else(|| "collab".into());
        match std::process::Command::new(bin).arg(&link).stdin(std::process::Stdio::null()).spawn() {
            Ok(_) => Opened::Launched,
            Err(_) => Opened::Copy(link),
        }
    }
}

/// A person's short name: the last six characters of the id.
pub fn short_name(u: &UserId) -> String {
    let s = u.as_str();
    format!("…{}", &s[s.len().saturating_sub(6)..])
}
