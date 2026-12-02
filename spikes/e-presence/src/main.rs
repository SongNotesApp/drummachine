//! Spike E: can a directory relay serve presence (collab question 30), and do trusted detail
//! presence and a pairwise direct-message sync work over weirdnet-net and weirdnet-service?
//! Everything runs over real TCP on 127.0.0.1 with real weirdnet-net nodes. Spike code, not shipped.
mod directory;

use directory::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_net::{DiscoveryMode, Handler, Keypair, Multiaddr, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::net::{NetDialer, Server};
use weirdnet_service::{AllowAll, Authorize, Caller, Client, FeedOptions, Hub, HubOptions, ProtocolId, ServiceError, Session, SessionOptions, State};

type Q = String;
type R = String;
struct H;
impl Handler<Q, R> for H {
    fn request(&self, _: &PeerId, q: Q) -> R {
        q
    }
}
type N = Arc<Node<Q, R>>;

fn start_node(kp: Keypair, listen: &str) -> N {
    let cfg = NodeConfig { listen: vec![listen.parse().unwrap()], discovery: DiscoveryMode::Disabled, ..Default::default() };
    Arc::new(Node::start(&WEIRDNET, kp, cfg, Arc::new(H)).unwrap())
}

fn local_addr(n: &N) -> Multiaddr {
    let all = n.reachable_addrs();
    all.iter()
        .find(|a| a.contains("/127.0.0.1/") && !a.contains("p2p-circuit"))
        .unwrap_or_else(|| panic!("no loopback addr in {all:?}"))
        .parse()
        .unwrap()
}

fn client_for(n: &N, servers: &[(&N, &Multiaddr)]) -> Client {
    let d = NetDialer::new(n.clone());
    for (s, a) in servers {
        d.hint(s.peer_id(), vec![(*a).clone()]);
    }
    Client::new(Arc::new(d))
}

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    let kb: f64 = s.lines().find(|l| l.starts_with("VmRSS")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
    kb / 1024.0
}
fn threads() -> usize {
    let s = std::fs::read_to_string("/proc/self/status").unwrap();
    s.lines().find(|l| l.starts_with("Threads")).unwrap().split_whitespace().nth(1).unwrap().parse().unwrap()
}

fn result(name: &str, pass: bool, detail: impl std::fmt::Display) {
    println!("RESULT {} {name}: {detail}", if pass { "PASS" } else { "FAIL" });
}

fn code(e: &ServiceError) -> String {
    match e {
        ServiceError::App { code, .. } => code.clone(),
        other => format!("{other}"),
    }
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[((v.len() as f64 - 1.0) * p) as usize]
}

struct Dir {
    node: N,
    addr: Multiaddr,
    dir: Arc<Directory>,
    _server: Server,
}

fn presence_proto() -> ProtocolId {
    ProtocolId::new("/songnotes/presence", 1).unwrap()
}

fn start_dir(cfg: Config) -> Dir {
    let node = start_node(Keypair::generate_ed25519(), "/ip4/127.0.0.1/tcp/0");
    let dir = Arc::new(Directory::new(cfg));
    let opts = SessionOptions::default().with_max_in_flight(256).with_max_queued(8192);
    let server = Server::builder(&node).service(&presence_proto(), Arc::new(DirService(dir.clone())), Arc::new(AllowAll), opts).start().unwrap();
    let addr = local_addr(&node);
    Dir { node, addr, dir, _server: server }
}

type Sess = Session<Req, Resp>;

async fn session(client: &Client, d: &Dir) -> Sess {
    client.session::<Req, Resp>(&d.node.peer_id().to_string(), &presence_proto()).await.unwrap()
}

async fn publish(s: &Sess, signed: Signed) -> Result<(), ServiceError> {
    s.call(&Req::Publish(signed)).await.map(|_| ())
}

async fn list_all(s: &Sess, limit: u32) -> (Vec<Signed>, usize) {
    let mut out = Vec::new();
    let mut after = None;
    let mut pages = 0;
    loop {
        let Resp::Page { items, next } = s.call(&Req::Page { after: after.clone(), limit }).await.unwrap() else { panic!() };
        out.extend(items);
        pages += 1;
        match next {
            Some(n) => after = Some(n),
            None => break,
        }
    }
    (out, pages)
}

fn listed(items: &[Signed], kp: &Keypair) -> bool {
    let k = kp.public().encode_protobuf();
    items.iter().any(|s| s.rec.key == k)
}

// ---------------------------------------------------------------- E1: behaviour and abuse controls
async fn e1_behaviour(expiry_report: tokio::sync::mpsc::UnboundedSender<String>) {
    let d = start_dir(Config::default());
    let cn = start_node(Keypair::generate_ed25519(), "/ip4/127.0.0.1/tcp/0");
    let client = client_for(&cn, &[(&d.node, &d.addr)]);
    let t = Instant::now();
    let s = session(&client, &d).await;
    println!("INFO session open (dial + Noise + yamux + hello): {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);

    // a. publish and read back, verify client-side
    let a = Keypair::generate_ed25519();
    publish(&s, Signed::sign(&a, "anna", Status::Online, 1, 60_000, false)).await.unwrap();
    let (items, _) = list_all(&s, 10).await;
    result(
        "publish-and-list",
        listed(&items, &a) && items.iter().all(|x| x.verify()),
        format!("{} listed, signatures verify on the reader", items.len()),
    );

    // b. forged and tampered records
    let victim = Keypair::generate_ed25519();
    let attacker = Keypair::generate_ed25519();
    let mut forged = Signed::sign(&attacker, "evil", Status::Online, 1, 60_000, false);
    forged.rec.key = victim.public().encode_protobuf(); // claims the victim's identity, signed by the attacker
    let e1 = publish(&s, forged).await.unwrap_err();
    let mut tampered = Signed::sign(&a, "anna", Status::Online, 2, 60_000, false);
    tampered.rec.status = Status::Busy; // changed after signing
    let e2 = publish(&s, tampered).await.unwrap_err();
    let (items, _) = list_all(&s, 10).await;
    result(
        "bad-signatures-dropped",
        code(&e1) == "bad-signature" && code(&e2) == "bad-signature" && !listed(&items, &victim),
        format!("forged -> {}, tampered -> {}", code(&e1), code(&e2)),
    );

    // c. banned identity
    let banned = Keypair::generate_ed25519();
    publish(&s, Signed::sign(&banned, "spam", Status::Online, 1, 60_000, false)).await.unwrap();
    d.dir.ban(&banned.public().encode_protobuf());
    let e = publish(&s, Signed::sign(&banned, "spam", Status::Online, 2, 60_000, false)).await.unwrap_err();
    let (items, _) = list_all(&s, 10).await;
    result("banned-refused-and-removed", code(&e) == "banned" && !listed(&items, &banned), format!("republish -> {}", code(&e)));

    // d. rate limit (6 per minute is the starting value; the 30 s refresh needs 2)
    let flood = Keypair::generate_ed25519();
    let mut ok = 0;
    let mut limited = 0;
    for seq in 1..=10 {
        match publish(&s, Signed::sign(&flood, "flood", Status::Online, seq, 60_000, false)).await {
            Ok(()) => ok += 1,
            Err(e) if code(&e) == "rate-limited" => limited += 1,
            Err(e) => panic!("{e}"),
        }
    }
    result("rate-limit-per-identity", ok == 6 && limited == 4, format!("10 rapid publishes: {ok} accepted, {limited} rate-limited"));

    // e. stale seq / replay and withdrawal tombstone (Invisible)
    let inv = Keypair::generate_ed25519();
    let online = Signed::sign(&inv, "ines", Status::Online, 5, 60_000, false);
    publish(&s, online.clone()).await.unwrap();
    let e = publish(&s, Signed::sign(&inv, "ines", Status::Busy, 4, 60_000, false)).await.unwrap_err();
    publish(&s, Signed::sign(&inv, "ines", Status::Online, 6, 60_000, true)).await.unwrap();
    let (items, _) = list_all(&s, 10).await;
    let gone = !listed(&items, &inv);
    let replay = publish(&s, online).await.unwrap_err();
    result(
        "withdraw-tombstone-and-replay",
        code(&e) == "stale-seq" && gone && code(&replay) == "stale-seq",
        format!("lower seq -> {}, withdrawn -> not listed, replay of the old record -> {}", code(&e), code(&replay)),
    );

    // f. time and size checks
    let late = Keypair::generate_ed25519();
    let mut future = Signed::sign(&late, "x", Status::Online, 1, 60_000, false);
    future.rec.issued_ms += 3_600_000;
    future.rec.expires_ms += 3_600_000;
    future.sig = late
        .sign(&{
            let mut v = b"songnotes-presence/1\0".to_vec();
            v.extend(serde_json::to_vec(&future.rec).unwrap());
            v
        })
        .unwrap();
    let e_future = publish(&s, future).await.unwrap_err();
    let e_ttl = publish(&s, Signed::sign(&late, "x", Status::Online, 1, 3_600_000, false)).await.unwrap_err();
    let e_big = publish(&s, Signed::sign(&late, &"n".repeat(500), Status::Online, 1, 60_000, false)).await.unwrap_err();
    result(
        "time-and-size-limits",
        code(&e_future) == "bad-time" && code(&e_ttl) == "bad-time" && code(&e_big) == "too-large",
        format!("future issue -> {}, 1 h expiry -> {}, 500-byte name -> {}", code(&e_future), code(&e_ttl), code(&e_big)),
    );

    // g. paging with no duplicates
    let ids: Vec<Keypair> = (0..25).map(|_| Keypair::generate_ed25519()).collect();
    for (n, k) in ids.iter().enumerate() {
        publish(&s, Signed::sign(k, &format!("p{n}"), Status::Away, 1, 60_000, false)).await.unwrap();
    }
    let (items, pages) = list_all(&s, 10).await;
    let uniq: HashSet<_> = items.iter().map(|x| x.rec.key.clone()).collect();
    result(
        "paging",
        uniq.len() == items.len() && ids.iter().all(|k| listed(&items, k)),
        format!("{} records in {pages} pages of 10, no duplicates", items.len()),
    );

    // h. expiry of a quiet node, with the real 60 s expiry (runs while the rest of the spike goes on)
    let quiet = Keypair::generate_ed25519();
    publish(&s, Signed::sign(&quiet, "quiet", Status::Online, 1, 60_000, false)).await.unwrap();
    let t0 = Instant::now();
    tokio::time::sleep(Duration::from_secs(55)).await;
    let (items, _) = list_all(&s, 50).await;
    let at55 = listed(&items, &quiet);
    tokio::time::sleep(Duration::from_secs(6)).await;
    let (items, _) = list_all(&s, 50).await;
    let at61 = listed(&items, &quiet);
    let _ = expiry_report.send(format!(
        "RESULT {} quiet-node-expires: listed at {:.0} s: {at55}, listed at {:.0} s: {at61} (60 s expiry, no goodbye message)",
        if at55 && !at61 { "PASS" } else { "FAIL" },
        55.0,
        t0.elapsed().as_secs_f64()
    ));
    // keep the directory and nodes alive until here
    drop(s);
    drop(d);
}

fn me_node() -> N {
    start_node(Keypair::generate_ed25519(), "/ip4/127.0.0.1/tcp/0")
}

// ---------------------------------------------------------------- E2: load, reach, memory
async fn e2_load() {
    let d = start_dir(Config { publishes_per_minute: 1000, ..Config::default() });
    let cn = me_node();
    let client = client_for(&cn, &[(&d.node, &d.addr)]);
    let s = Arc::new(session(&client, &d).await);
    let rss0 = rss_mb();
    for n in [1_000usize, 10_000] {
        let ids: Vec<Arc<Keypair>> = (0..n).map(|_| Arc::new(Keypair::generate_ed25519())).collect();
        let base = d.dir.count();
        let sem = Arc::new(tokio::sync::Semaphore::new(64));
        let mut set = tokio::task::JoinSet::new();
        let t = Instant::now();
        for (i, k) in ids.iter().enumerate() {
            let (s, k, sem) = (s.clone(), k.clone(), sem.clone());
            set.spawn(async move {
                let _p = sem.acquire().await.unwrap();
                let rec = Signed::sign(&k, &format!("user-{i}"), Status::Online, 1, 60_000, false);
                let t = Instant::now();
                let r = publish(&s, rec).await;
                (t.elapsed().as_secs_f64() * 1000.0, r.is_ok())
            });
        }
        let mut lat = Vec::new();
        let mut failed = 0;
        while let Some(r) = set.join_next().await {
            let (l, ok) = r.unwrap();
            lat.push(l);
            if !ok {
                failed += 1;
            }
        }
        let secs = t.elapsed().as_secs_f64();
        let (p50, p99) = (pct(&mut lat.clone(), 0.5), pct(&mut lat, 0.99));
        let t = Instant::now();
        let (items, pages) = list_all(&s, 500).await;
        let list_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let all_ok = items.iter().all(|x| x.verify());
        let verify_ms = t.elapsed().as_secs_f64() * 1000.0;
        let bytes: usize = items.iter().map(|x| serde_json::to_vec(x).unwrap().len()).sum();
        result(
            &format!("load-{n}-identities"),
            failed == 0 && items.len() == base + n && all_ok,
            format!(
                "publish {:.0}/s over one session (64 in flight), per-call p50 {p50:.1} ms p99 {p99:.1} ms, {failed} failed; full list {} records in {pages} pages: {list_ms:.0} ms, client verification of all signatures {verify_ms:.0} ms; avg record {} bytes (JSON); process RSS {:.0} -> {:.0} MB (client and server share the process)",
                n as f64 / secs,
                items.len(),
                bytes / items.len().max(1),
                rss0,
                rss_mb()
            ),
        );
        // refresh round: seq 2 for every identity, as the 30 s refresh would do
        let mut set = tokio::task::JoinSet::new();
        let t = Instant::now();
        for (i, k) in ids.iter().enumerate() {
            let (s, k, sem) = (s.clone(), k.clone(), sem.clone());
            set.spawn(async move {
                let _p = sem.acquire().await.unwrap();
                publish(&s, Signed::sign(&k, &format!("user-{i}"), Status::Online, 2, 60_000, false)).await.is_ok()
            });
        }
        let mut ok = 0;
        while let Some(r) = set.join_next().await {
            if r.unwrap() {
                ok += 1;
            }
        }
        let rate = n as f64 / t.elapsed().as_secs_f64();
        result(
            &format!("refresh-{n}-identities"),
            ok == n,
            format!(
                "{ok} refreshes at {rate:.0}/s; {n} identities refreshing every 30 s need {:.0}/s, so headroom is x{:.0}",
                n as f64 / 30.0,
                rate / (n as f64 / 30.0)
            ),
        );
    }
}

// ---------------------------------------------------------------- E3: many real nodes, failover
async fn e3_reach_failover() {
    let d1 = start_dir(Config::default());
    let d2 = start_dir(Config::default());
    let t = Instant::now();
    let count = 40;
    let th0 = threads();
    let mut nodes = Vec::new();
    let mut tasks = tokio::task::JoinSet::new();
    for i in 0..count {
        let kp = Keypair::generate_ed25519();
        let node = me_node();
        let client = client_for(&node, &[(&d1.node, &d1.addr), (&d2.node, &d2.addr)]);
        let ident = Arc::new(kp);
        let (p1, p2) = (d1.node.peer_id().to_string(), d2.node.peer_id().to_string());
        nodes.push(node);
        let ident2 = ident.clone();
        tasks.spawn(async move {
            // a node publishes to every directory it knows (client-held list)
            let mut ok = 0;
            for p in [p1, p2] {
                let s = client.session::<Req, Resp>(&p, &presence_proto()).await.unwrap();
                if publish(&s, Signed::sign(&ident2, &format!("node-{i}"), Status::Online, 1, 60_000, false)).await.is_ok() {
                    ok += 1;
                }
            }
            ok
        });
    }
    let mut published = 0;
    while let Some(r) = tasks.join_next().await {
        published += r.unwrap();
    }
    let secs = t.elapsed().as_secs_f64();
    result(
        "reach-40-real-nodes",
        published == count * 2 && d1.dir.count() == count && d2.dir.count() == count,
        format!(
            "{count} nodes (one weirdnet-net node each, real TCP) published to 2 directories in {secs:.2} s; directory 1 lists {}, directory 2 lists {}; process threads {th0} -> {}",
            d1.dir.count(),
            d2.dir.count(),
            threads()
        ),
    );

    // failover: a reader with a list [d1, d2]; d1 goes away
    let reader = me_node();
    let client = client_for(&reader, &[(&d1.node, &d1.addr), (&d2.node, &d2.addr)]);
    let s1 = session(&client, &d1).await;
    let before = list_all(&s1, 100).await.0.len();
    let d1_dir = d1.dir.clone();
    let Dir { node, _server, .. } = d1;
    drop(_server);
    node.halt();
    let stopped = Arc::try_unwrap(node).map(|n| n.stop()).is_ok();
    println!("INFO directory 1 node stopped cleanly: {stopped}");
    let _ = d1_dir;
    let t = Instant::now();
    let r = tokio::time::timeout(Duration::from_secs(15), s1.call(&Req::Count)).await;
    let detect = t.elapsed().as_secs_f64();
    let failed = !matches!(r, Ok(Ok(_)));
    let t = Instant::now();
    let s2 = session(&client, &d2).await;
    let after = list_all(&s2, 100).await.0.len();
    result(
        "failover-to-second-directory",
        failed && before == count && after == count,
        format!(
            "directory 1 halted: its session call then {} after {detect:.2} s; new session to directory 2 and full list ({after} records) took {:.0} ms",
            match r {
                Ok(Ok(_)) => "still answered".to_string(),
                Ok(Err(e)) => format!("failed ({e})"),
                Err(_) => "timed out at 15 s".into(),
            },
            t.elapsed().as_secs_f64() * 1000.0
        ),
    );
    drop(nodes);
}

// ---------------------------------------------------------------- E4: trusted detail presence
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Detail {
    status_line: String,
    last_seen_ms: i64,
    project: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum DetailDelta {
    Status(String),
    Project(Option<String>),
}
impl State for Detail {
    type Delta = DetailDelta;
    fn apply(&mut self, d: &DetailDelta) {
        match d {
            DetailDelta::Status(s) => self.status_line = s.clone(),
            DetailDelta::Project(p) => self.project = p.clone(),
        }
        self.last_seen_ms = now_ms();
    }
    fn coalesce_key(d: &DetailDelta) -> Option<String> {
        Some(match d {
            DetailDelta::Status(_) => "status".into(),
            DetailDelta::Project(_) => "project".into(),
        })
    }
}

async fn e4_detail_presence() {
    let host = me_node();
    let host_addr = local_addr(&host);
    let trusted_node = me_node();
    let stranger_node = me_node();
    let trusted_peer = trusted_node.peer_id().to_string();
    let hub: Arc<Hub<String, Detail>> = Arc::new(Hub::new(HubOptions::default()));
    hub.insert("detail".to_string(), Detail { status_line: "mixing".into(), last_seen_ms: now_ms(), project: Some("Sunday demo".into()) });
    let auth: Arc<dyn Authorize> = Arc::new(move |c: &Caller, _a: &weirdnet_service::Access| {
        if c.peer == trusted_peer {
            Ok(weirdnet_service::Admitted::new(c.peer.clone()))
        } else {
            Err(ServiceError::Refused { reason: "not-trusted".into() })
        }
    });
    let proto = ProtocolId::new("/songnotes/detail", 1).unwrap();
    let _server = Server::builder(&host)
        .feed(&proto, hub.clone(), |_t: &String| weirdnet_service::Access::new("detail.read"), auth, FeedOptions::default())
        .start()
        .unwrap();
    let mk = |n: &N| {
        let d = NetDialer::new(n.clone());
        d.hint(host.peer_id(), vec![host_addr.clone()]);
        Client::new(Arc::new(d))
    };
    let t = Instant::now();
    let mut sub = mk(&trusted_node).subscribe::<String, Detail>(&host.peer_id().to_string(), &proto, "detail".to_string(), None).await.unwrap();
    let first = sub.next().await.unwrap().unwrap();
    let snap_ms = t.elapsed().as_secs_f64() * 1000.0;
    let snap_ok = matches!(&first, weirdnet_service::Event::Snapshot { state, .. } if state.project.as_deref() == Some("Sunday demo"));
    let t = Instant::now();
    hub.publish(&"detail".to_string(), DetailDelta::Status("on a break".into())).unwrap();
    let mut got = false;
    for _ in 0..5 {
        if let Some(Ok(weirdnet_service::Event::Deltas { items, .. })) = sub.next().await {
            got = items.iter().any(|(_, d)| matches!(d, DetailDelta::Status(s) if s == "on a break"));
            break;
        }
    }
    let delta_ms = t.elapsed().as_secs_f64() * 1000.0;
    let stranger = mk(&stranger_node).subscribe::<String, Detail>(&host.peer_id().to_string(), &proto, "detail".to_string(), None).await;
    let refused = match stranger {
        Err(e) => format!("{e}"),
        Ok(mut s) => match s.next().await {
            Some(Err(e)) => format!("{e}"),
            other => format!("NOT REFUSED: {other:?}"),
        },
    };
    result(
        "detail-presence-trusted-only",
        snap_ok && got && refused.contains("not-trusted"),
        format!("trusted node: snapshot in {snap_ms:.0} ms (includes dial), delta in {delta_ms:.1} ms; untrusted node refused: '{refused}'"),
    );
}

// ---------------------------------------------------------------- E5: pairwise DM sync after an offline gap
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Msg {
    author: String,
    seq: u64,
    sent_ms: i64,
    sealed: weirdnet_net::Sealed,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum DmReq {
    /// Everything the partner wrote after `after`; `after` also tells the author what was delivered.
    Fetch { after: u64 },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum DmResp {
    Msgs(Vec<Msg>),
}
struct DmStore {
    me: String,
    partner: String,
    exchange: String,
    key: weirdnet_net::Key32,
    mine: Mutex<Vec<Msg>>,
    theirs: Mutex<Vec<Msg>>,
    delivered_upto: Mutex<u64>,
}
struct DmSvc(Arc<DmStore>);
impl weirdnet_service::Service for DmSvc {
    type Request = DmReq;
    type Response = DmResp;
    fn access(&self, _r: &DmReq) -> weirdnet_service::Access {
        weirdnet_service::Access::new("dm.fetch")
    }
    async fn call(&self, _w: weirdnet_service::Admitted, r: DmReq) -> Result<DmResp, ServiceError> {
        let DmReq::Fetch { after } = r;
        let s = &self.0;
        {
            let mut d = s.delivered_upto.lock().unwrap();
            *d = (*d).max(after);
        }
        Ok(DmResp::Msgs(s.mine.lock().unwrap().iter().filter(|m| m.seq > after).cloned().collect()))
    }
}
impl DmStore {
    fn send(&self, text: &str) -> u64 {
        let mut mine = self.mine.lock().unwrap();
        let seq = mine.len() as u64 + 1;
        let me: PeerId = self.me.parse().unwrap();
        let to: PeerId = self.partner.parse().unwrap();
        let sealed = WEIRDNET.seal_msg(&self.key, &self.exchange, &me, &to, text.as_bytes()).unwrap();
        mine.push(Msg { author: self.me.clone(), seq, sent_ms: now_ms(), sealed });
        seq
    }
    fn open(&self, m: &Msg) -> Option<String> {
        let (from, to): (PeerId, PeerId) = (m.author.parse().ok()?, self.me.parse().ok()?);
        WEIRDNET.open_msg(&self.key, &self.exchange, &from, &to, &m.sealed).ok().map(|p| String::from_utf8_lossy(&p).into_owned())
    }
    async fn pull(&self, client: &Client, partner_node: &str) -> Result<usize, ServiceError> {
        let proto = ProtocolId::new("/songnotes/dm", 1).unwrap();
        let s = client.session::<DmReq, DmResp>(partner_node, &proto).await?;
        let after = self.theirs.lock().unwrap().last().map_or(0, |m| m.seq);
        let DmResp::Msgs(msgs) = s.call(&DmReq::Fetch { after }).await?;
        let mut theirs = self.theirs.lock().unwrap();
        let n = msgs.len();
        for m in msgs {
            if m.author == self.partner && m.seq == theirs.last().map_or(0, |x| x.seq) + 1 && self.open_unlocked(&m) {
                theirs.push(m);
            }
        }
        Ok(n)
    }
    fn open_unlocked(&self, m: &Msg) -> bool {
        self.open(m).is_some()
    }
}

fn dm_server(node: &N, store: Arc<DmStore>) -> Server {
    let partner = store.partner.clone();
    let auth: Arc<dyn Authorize> = Arc::new(move |c: &Caller, _a: &weirdnet_service::Access| {
        if c.peer == partner {
            Ok(weirdnet_service::Admitted::new(c.peer.clone()))
        } else {
            Err(ServiceError::Refused { reason: "not-a-participant".into() })
        }
    });
    Server::builder(node)
        .service(&ProtocolId::new("/songnotes/dm", 1).unwrap(), Arc::new(DmSvc(store)), auth, SessionOptions::default())
        .start()
        .unwrap()
}

async fn e5_dm_sync() {
    let (ka, kb) = (Keypair::generate_ed25519(), Keypair::generate_ed25519());
    let (a_id, b_id) = (ka.public().to_peer_id().to_string(), kb.public().to_peer_id().to_string());
    // Key the two-person conversation with weirdnet-net's own key exchange (offer, answer, derived key).
    let now = now_ms();
    let t = Instant::now();
    let (offer, secret) = WEIRDNET.offer(&ka, "anna", vec![], weirdnet_net::profile::invite_scope("songnotes-dm", "contact"), now, 60_000).unwrap();
    WEIRDNET.verify_offer(&offer, now).unwrap();
    let (answer, on_b) = WEIRDNET.answer(&kb, &offer, "ben", vec![], now).unwrap();
    let on_a = WEIRDNET.complete(&answer, &offer, &secret[..]).unwrap();
    let keyed_ms = t.elapsed().as_secs_f64() * 1000.0;
    let same_code = on_a.short_code == on_b.short_code;
    let mk = |me: &str, partner: &str, d: weirdnet_net::Derived| {
        Arc::new(DmStore {
            me: me.into(),
            partner: partner.into(),
            exchange: offer.id.clone(),
            key: d.key,
            mine: Default::default(),
            theirs: Default::default(),
            delivered_upto: Mutex::new(0),
        })
    };
    let (sa, sb) = (mk(&a_id, &b_id, on_a), mk(&b_id, &a_id, on_b));

    let na = start_node(ka, "/ip4/127.0.0.1/tcp/0");
    let nb = start_node(kb.clone(), "/ip4/127.0.0.1/tcp/0");
    let (aa, ab) = (local_addr(&na), local_addr(&nb));
    let _sva = dm_server(&na, sa.clone());
    let svb = dm_server(&nb, sb.clone());
    let ca = client_for(&na, &[(&nb, &ab)]);
    let cb = client_for(&nb, &[(&na, &aa)]);

    // both online: anna writes, ben pulls
    sa.send("m1: hello");
    sb.pull(&cb, &a_id).await.unwrap();
    let online_ok = sb.theirs.lock().unwrap().iter().filter_map(|m| sb.open(m)).collect::<Vec<_>>() == ["m1: hello"];

    // ben goes offline; anna writes three more (they wait on her node); ben comes back and pulls
    drop(svb);
    nb.halt();
    drop(nb);
    sa.send("m2: are you there");
    sa.send("m3: ping");
    sa.send("m4: call me");
    let port = ab.to_string().split('/').nth(4).unwrap().to_string();
    let nb2 = start_node(kb, &format!("/ip4/127.0.0.1/tcp/{port}"));
    let _svb2 = dm_server(&nb2, sb.clone());
    let cb2 = client_for(&nb2, &[(&na, &aa)]);
    let t = Instant::now();
    let n = sb.pull(&cb2, &a_id).await.unwrap();
    let catch_up_ms = t.elapsed().as_secs_f64() * 1000.0;
    let texts: Vec<String> = sb.theirs.lock().unwrap().iter().filter_map(|m| sb.open(m)).collect();
    let gap_ok = n == 3 && texts.len() == 4 && texts[3] == "m4: call me";

    // ben replies, anna pulls; her delivery state comes from ben's cursor
    sb.send("r1: yes, back");
    let ab2 = local_addr(&nb2);
    let ca2 = client_for(&na, &[(&nb2, &ab2)]);
    let _ = ca;
    sa.pull(&ca2, &b_id).await.unwrap();
    sb.pull(&cb2, &a_id).await.unwrap(); // ben's next sync carries his cursor, which is anna's delivery receipt
    let reply_ok = sa.theirs.lock().unwrap().iter().filter_map(|m| sa.open(m)).collect::<Vec<_>>() == ["r1: yes, back"];
    let delivered = *sa.delivered_upto.lock().unwrap();

    // a third node and a wrong-direction open are refused
    let nc = me_node();
    let cc = client_for(&nc, &[(&na, &aa)]);
    let proto = ProtocolId::new("/songnotes/dm", 1).unwrap();
    let outsider = cc.session::<DmReq, DmResp>(&a_id, &proto).await;
    let outsider_refused = match outsider {
        Err(e) => format!("{e}"),
        Ok(s) => match s.call(&DmReq::Fetch { after: 0 }).await {
            Err(e) => format!("{e}"),
            Ok(_) => "NOT REFUSED".into(),
        },
    };
    let m1 = sa.mine.lock().unwrap()[0].clone();
    let (pa, pb): (PeerId, PeerId) = (a_id.parse().unwrap(), b_id.parse().unwrap());
    let wrong_dir = WEIRDNET.open_msg(&sb.key, &offer.id, &pb, &pa, &m1.sealed).is_err();
    result(
        "dm-sync-pairwise",
        same_code && online_ok && gap_ok && reply_ok && outsider_refused.contains("not-a-participant") && wrong_dir && delivered == 4,
        format!(
            "conversation keyed by a weirdnet-net key exchange (both sides derive the same key, short code match: {same_code}, {keyed_ms:.1} ms); online delivery ok; after an offline gap ben's node pulled {n} waiting messages in {catch_up_ms:.0} ms (restart not included) and opened all {}; reply reached anna; anna's delivery cursor = {delivered}; a third node was refused ('{outsider_refused}'); a message opened in the wrong direction fails: {wrong_dir}",
            texts.len()
        ),
    );
}

#[tokio::main]
async fn main() {
    let which = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let rest = async {
        let lim = Duration::from_secs(90);
        macro_rules! run {
            ($n:literal, $e:expr) => {
                if which == "all" || which == $n {
                    if tokio::time::timeout(lim, $e).await.is_err() {
                        println!("RESULT FAIL {}: timed out after 90 s", $n);
                    }
                }
            };
        }
        run!("e2", e2_load());
        run!("e3", e3_reach_failover());
        run!("e4", e4_detail_presence());
        run!("e5", e5_dm_sync());
    };
    let first = async {
        if which == "all" || which == "e1" {
            e1_behaviour(tx).await;
        }
    };
    tokio::join!(first, rest);
    while let Ok(line) = rx.try_recv() {
        println!("{line}");
    }
}
