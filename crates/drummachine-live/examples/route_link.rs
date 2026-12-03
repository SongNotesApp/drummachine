//! The drum machine's output routed to another process or machine (SongNotes S2), on weirdnet-audio-stream's remote executor.
//!
//! The sender plays the starter project into a 48 kHz router (source `dm/out`) and sends that port to any node the graph routes
//! it to. A sink renders a 44.1 kHz router on a device clock that may drift, receives `dm/out` into a tap (`<name>/in`), prints
//! the link's numbers every second and writes what it heard to a WAV. Only peers listed in the allow file may listen (standing
//! in for the collab project granting `route.connect`); a sink started with `--register` adds itself there first.
//!
//! ```sh
//! cargo run --release -p drummachine-live --example route_link -- send --link /tmp/dm-link --allow /tmp/dm-allow
//! cargo run --release -p drummachine-live --example route_link -- sink --link /tmp/dm-link --register /tmp/dm-allow --drift-ppm 150 --seconds 20 --wav /tmp/dm-heard.wav
//! cargo run --release -p drummachine-live --example route_link -- sink --name stranger --link /tmp/dm-link --seconds 5
//! ```
//!
//! S4: `send --transport /tmp/transport-link` follows the session transport of a weirdnet-songnotes host (for example
//! `cargo run --example metronome -- host --link /tmp/transport-link` in weirdnet-songnotes) instead of playing at once: it starts
//! on the host's start and takes the host's tempo changes on their bar.
//!
//! The monitor (S1b) records two instances: `send --name dm1` and `send --name dm2 --device-latency 1024`. The second plays
//! as a device with 1024 frames of output latency would (its output delayed by that much) and reports it as the port's latency
//! record, `latency=1024` after the address in its link file. A sink takes `--from NODE` (default `dm`).
//!
//! CA: `send --collab PROJECT` is the drum machine as a stage app of a collab project. It registers with this machine's collab
//! app (the owner-only local registry; `--registry DIR` for another), which reports it to the host with its peer id. Instead of
//! the allow file, only peers the host says may `route.connect` to this user's audio may listen (asked every 5 s, failing
//! closed). With `--transport collab` it follows the session transport the host's collab app serves.
//!
//! On two machines, start the sender with `--listen /ip4/0.0.0.0/tcp/PORT` and copy the link file (one line: peer id and
//! address) to the other machine, editing the address if needed; copy the sink's printed peer id into the allow file.
use drummachine_live::clocked::Clocked;
use drummachine_live::suite::{Step, SuiteFollow};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use weirdnet_audio_engine::router::{RouterControl, router};
use weirdnet_audio_engine::{EngineOptions, RenderFn, SinkConfig};
use weirdnet_audio_route::{ConnectOptions, Direction, Executor, Graph, NodeId, PortFormat, PortId, PortInfo};
use weirdnet_audio_stream::StreamId;
use weirdnet_audio_stream::clock::monotonic;
use weirdnet_audio_stream::net::AllowAll;
use weirdnet_audio_stream::remote::{LinkState, Peers, RemoteExecutor, RemoteOptions};
use weirdnet_net::{DiscoveryMode, Handler, Keypair, Multiaddr, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::Client;
use weirdnet_service::net::NetDialer;
use weirdnet_songnotes::perm::ROUTE_CONNECT;
use weirdnet_songnotes::service::RE_AUTH_MS;
use weirdnet_songnotes::stage::PeerGate;
use weirdnet_songnotes::transport::service::sync;
use weirdnet_songnotes::transport::{Ready, SYNC_MS, TransportFollower};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn num<T: std::str::FromStr>(args: &[String], name: &str, default: T) -> T {
    arg(args, name).and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn graph(from: &str, sink: &str) -> Graph {
    let mut g = Graph::new();
    g.add_port(PortInfo::audio(from, "out", Direction::Out, PortFormat::STEREO)).expect("a port");
    g.add_port(PortInfo::audio(sink, "in", Direction::In, PortFormat::STEREO)).expect("a port");
    g.connect(&PortId::of(&NodeId::new(from), "out"), &PortId::of(&NodeId::new(sink), "in"), ConnectOptions::default()).expect("a connection");
    g
}

/// `render` delayed by `frames` (stereo), as a device with that output latency would play it. Allocates only here.
fn delayed(mut render: RenderFn, frames: usize) -> RenderFn {
    if frames == 0 {
        return render;
    }
    let (mut line, mut pos) = (vec![0.0f32; frames * 2], 0usize);
    Box::new(move |out: &mut [f32]| {
        render(out);
        for s in out.iter_mut() {
            std::mem::swap(s, &mut line[pos]);
            pos = (pos + 1) % line.len();
        }
    })
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let role = args.first().cloned().unwrap_or_default();
    let link = arg(&args, "--link").unwrap_or_else(|| std::env::temp_dir().join("dm-link").display().to_string());
    let listen = arg(&args, "--listen").unwrap_or_else(|| "/ip4/127.0.0.1/tcp/0".into());
    let cfg =
        NodeConfig { listen: vec![listen.parse().map_err(|e| format!("--listen: {e}"))?], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
    let _g = rt.enter();
    let node = Arc::new(Node::start(&WEIRDNET, Keypair::generate_ed25519(), cfg, Arc::new(H)).map_err(|e| e.to_string())?);
    let drift: f64 = num(&args, "--drift-ppm", 0.0);
    match role.as_str() {
        "send" => send(&args, node, &rt, &link, drift),
        "sink" => sink(&args, node, &rt, &link, drift),
        _ => Err("usage: route_link send|sink [options] (see the file's header)".into()),
    }
}

fn send(args: &[String], node: Arc<Node<String, String>>, rt: &tokio::runtime::Runtime, link: &str, drift: f64) -> Result<(), String> {
    let allow = arg(args, "--allow").unwrap_or_else(|| std::env::temp_dir().join("dm-allow").display().to_string());
    let rate = 48_000;
    let mut store = drummachine_core::MemoryStore::new();
    let mut project = drummachine_core::starter::starter_project(&mut store).map_err(|e| e.to_string())?;
    let registry = weirdnet_audio_plugin::Registry::with_builtins();
    let (mut live, audio) = drummachine_core::Live::new(SinkConfig::new(rate, 2), EngineOptions::default()).map_err(|e| e.to_string())?;
    live.set_project(&project, &store, &registry).map_err(|e| e.to_string())?;
    let collab = match arg(args, "--collab") {
        Some(p) => Some(join_collab(args, &node, rt, &p)?),
        None => None,
    };
    let suite = match arg(args, "--transport") {
        Some(t) if t == "collab" => {
            let c = collab.as_ref().ok_or("--transport collab needs --collab PROJECT")?;
            Some(follow_host(&node, rt, &c.host, &c.host_addrs, &live)?)
        }
        Some(t) => {
            let line = std::fs::read_to_string(&t).map_err(|e| format!("{t}: {e} (start the transport host first)"))?;
            let (peer, addr) = line.trim().split_once(' ').ok_or("a bad transport link file")?;
            Some(follow_host(&node, rt, peer, &[addr.to_string()], &live)?)
        }
        None => {
            live.play();
            None
        }
    };
    let mut follow = SuiteFollow::new(256, project.tempo.bpm);
    let (mut control, raudio) = router(SinkConfig::new(rate, 2));
    let me = arg(args, "--name").unwrap_or_else(|| "dm".into());
    if me.is_empty() || me.contains(['/', '>', '<']) {
        return Err("--name has no slashes or angle brackets".into());
    }
    let latency: usize = num(args, "--device-latency", 0);
    control.add_source(&format!("{me}/out"), delayed(audio.into_render(), latency)).map_err(|e| e.to_string())?;
    let control = Arc::new(Mutex::new(control));
    let _device = Clocked::start(raudio.into_render(), rate, 2, 256, drift);
    let allow_file = allow.clone();
    let gate = collab.as_ref().map(|c| c.gate.clone());
    let auth = Arc::new(move |peer: &PeerId, _: &StreamId| {
        if let Some(g) = &gate {
            let r = g.lock().unwrap_or_else(|e| e.into_inner()).check(&peer.to_string(), now_ms());
            if let Err(e) = &r {
                println!("refused {peer}: {e}");
            }
            return r.map(|_| ());
        }
        let listed = std::fs::read_to_string(&allow_file).unwrap_or_default();
        if listed.lines().any(|l| l.trim() == peer.to_string()) { Ok(()) } else { Err("no route.connect for this peer".to_string()) }
    });
    let peers: Arc<dyn Peers> = Arc::new(|_: &NodeId| None);
    let mut exec = RemoteExecutor::start(node.clone(), control.clone(), peers, auth, monotonic(), rt.handle().clone(), RemoteOptions::default())
        .map_err(|e| e.to_string())?;
    exec.apply(&graph(&me, "sink")).map_err(|e| e.to_string())?;
    let addr = node.reachable_addrs().into_iter().find(|a| !a.contains("p2p-circuit")).ok_or("no address")?;
    let reported = if latency > 0 { format!(" latency={latency}") } else { String::new() };
    std::fs::write(link, format!("{} {addr}{reported}\n", node.peer_id())).map_err(|e| e.to_string())?;
    println!(
        "sending {me}/out (the starter project at {rate} Hz, device drift {drift} ppm, device latency {latency} frames) as {} at {addr}",
        node.peer_id()
    );
    println!("link file {link}; listeners must be listed in {allow}");
    let seconds: f64 = num(args, "--seconds", f64::INFINITY);
    let start = Instant::now();
    let mut next = 1.0;
    while start.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(2));
        if let Some(f) = &suite {
            let f = f.lock().unwrap_or_else(|e| e.into_inner()).clone();
            match follow.tick(&live, &f) {
                Some(Step::Tempo(bpm)) => {
                    project.set_tempo(bpm).map_err(|e| e.to_string())?;
                    live.set_project(&project, &store, &registry).map_err(|e| e.to_string())?;
                    println!("{:.1} s: tempo {bpm} from the session", start.elapsed().as_secs_f64());
                }
                Some(Step::Did(a)) => println!("{:.1} s: follow {a:?}", start.elapsed().as_secs_f64()),
                None => {}
            }
        }
        if start.elapsed().as_secs_f64() >= next {
            next += 1.0;
            for r in exec.reports() {
                println!("{:.0} s: {} {:?}, {} frames sent", start.elapsed().as_secs_f64(), r.from, r.state, r.frames);
            }
            if suite.is_some() {
                let fl = &follow.run.follower;
                println!("   following the session: error {} frames, worst {}, {} corrections", fl.last_error, fl.worst_error, fl.corrections);
            }
        }
    }
    Ok(())
}

/// Syncs with the transport host in `link` (peer id and address) every 250 ms on the engine's clock.
fn now_ms() -> i64 {
    weirdnet_songnotes::live::service::now_ms()
}

/// Being a stage app of a collab project: the registry entry (kept while it runs), the host and who may listen.
struct Collab {
    _entry: weirdnet_songnotes::local::Registered,
    host: String,
    host_addrs: Vec<String>,
    gate: Arc<Mutex<PeerGate>>,
}

fn join_collab(args: &[String], node: &Arc<Node<String, String>>, rt: &tokio::runtime::Runtime, project: &str) -> Result<Collab, String> {
    use weirdnet_songnotes::local::{self, COLLAB_APP, Entry, Registry};
    let dir = arg(args, "--registry").map(std::path::PathBuf::from).unwrap_or_else(Registry::default_dir);
    let registry = Registry::open(&dir).map_err(|e| e.to_string())?;
    let addrs: Vec<String> = node.reachable_addrs().into_iter().filter(|a| !a.contains("p2p-circuit")).collect();
    let me = Entry {
        instance: format!("route_link-{}", std::process::id()),
        app: "drummachine".into(),
        pid: std::process::id(),
        peer: node.peer_id().to_string(),
        addrs,
        since_ms: now_ms().max(0) as u64,
    };
    let entry = registry.register(&me).map_err(|e| e.to_string())?;
    let collab = registry.of_app(COLLAB_APP).into_iter().max_by_key(|e| e.since_ms).ok_or("the collab app is not running")?;
    let dialer = Arc::new(NetDialer::new(node.clone()));
    let hint = |peer: &str, addrs: &[String]| {
        if let Ok(p) = peer.parse::<PeerId>() {
            dialer.hint(p, addrs.iter().filter_map(|a| a.parse::<Multiaddr>().ok()).collect());
        }
    };
    hint(&collab.peer, &collab.addrs);
    let client = Client::new(dialer.clone());
    let view = rt
        .block_on(local::view_from(&client, &collab, project, "drummachine", weirdnet_songnotes::Activity::Active))
        .map_err(|e| format!("the collab app: {e}"))?;
    let host = view.view.host.to_string();
    println!("collab project {project}: you are {} in {}, host {host}", short(&view.me.to_string()), view.view.title);
    let gate = Arc::new(Mutex::new(PeerGate::new(ROUTE_CONNECT)));
    let (g, project) = (gate.clone(), project.to_string());
    rt.spawn(async move {
        loop {
            // the view keeps this app's presence (and so its peer) fresh at the host; then who may listen
            let _ = local::view_from(&client, &collab, &project, "drummachine", weirdnet_songnotes::Activity::Active).await;
            match local::peers_from(&client, &collab, &project, ROUTE_CONNECT).await {
                Ok(rows) => {
                    let line: Vec<String> =
                        rows.iter().map(|r| format!("{}:{}={}", r.app, short(&r.peer), if r.right.allowed() { "yes" } else { "no" })).collect();
                    println!("may listen: {}", if line.is_empty() { "nobody".into() } else { line.join(" ") });
                    g.lock().unwrap_or_else(|e| e.into_inner()).apply(&rows, now_ms());
                }
                Err(e) => eprintln!("who may listen: {e}"),
            }
            tokio::time::sleep(Duration::from_millis(RE_AUTH_MS as u64)).await;
        }
    });
    Ok(Collab { _entry: entry, host, host_addrs: view.host_addrs, gate })
}

fn short(id: &str) -> &str {
    &id[id.len().saturating_sub(6)..]
}

fn follow_host(
    node: &Arc<Node<String, String>>,
    rt: &tokio::runtime::Runtime,
    peer: &str,
    addrs: &[String],
    live: &drummachine_core::Live,
) -> Result<Arc<Mutex<TransportFollower>>, String> {
    let dialer = Arc::new(NetDialer::new(node.clone()));
    dialer.hint(peer.parse().map_err(|e| format!("{e:?}"))?, addrs.iter().filter_map(|a| a.parse::<Multiaddr>().ok()).collect());
    let client = Client::new(dialer);
    let f = Arc::new(Mutex::new(TransportFollower::new()));
    f.lock().unwrap_or_else(|e| e.into_inner()).set_ready(Ready {
        app: "drummachine".into(),
        instance: "route_link".into(),
        output_latency_frames: 0,
        sample_rate: 48_000,
    });
    let clock = SuiteFollow::engine_clock(live);
    let (f2, host) = (f.clone(), peer.to_string());
    rt.spawn(async move {
        loop {
            if let Err(e) = sync(&client, &host, &f2, &clock).await {
                eprintln!("transport sync: {e}");
            }
            tokio::time::sleep(Duration::from_millis(SYNC_MS)).await;
        }
    });
    println!("following the session transport hosted by {peer}");
    Ok(f)
}

fn sink(args: &[String], node: Arc<Node<String, String>>, rt: &tokio::runtime::Runtime, link: &str, drift: f64) -> Result<(), String> {
    let name = arg(args, "--name").unwrap_or_else(|| "sink".into());
    let from = arg(args, "--from").unwrap_or_else(|| "dm".into());
    let seconds: f64 = num(args, "--seconds", 10.0);
    let wav = arg(args, "--wav");
    let rate = 44_100;
    if let Some(allow) = arg(args, "--register") {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&allow).map_err(|e| e.to_string())?;
        writeln!(f, "{}", node.peer_id()).map_err(|e| e.to_string())?;
    }
    let line = std::fs::read_to_string(link).map_err(|e| format!("{link}: {e} (start the sender first)"))?;
    let mut parts = line.split_whitespace();
    let peer: PeerId = parts.next().ok_or("an empty link file")?.parse().map_err(|e| format!("peer: {e:?}"))?;
    let addr: Multiaddr = parts.next().ok_or("no address in the link file")?.parse().map_err(|e| format!("address: {e}"))?;
    let (mut control, raudio) = router(SinkConfig::new(rate, 2));
    let tap = control.add_tap(&format!("{name}/in"), rate as usize * 2).map_err(|e| e.to_string())?;
    let control: Arc<Mutex<RouterControl>> = Arc::new(Mutex::new(control));
    let _device = Clocked::start(raudio.into_render(), rate, 2, 256, drift);
    let wanted = from.clone();
    let peers: Arc<dyn Peers> = Arc::new(move |n: &NodeId| (n.as_str() == wanted).then(|| (peer, vec![addr.clone()])));
    let mut exec =
        RemoteExecutor::start(node.clone(), control, peers, Arc::new(AllowAll), monotonic(), rt.handle().clone(), RemoteOptions::default())
            .map_err(|e| e.to_string())?;
    exec.apply(&graph(&from, &name)).map_err(|e| e.to_string())?;
    println!("{name} ({}) receiving {from}/out at {rate} Hz, device drift {drift} ppm, for {seconds} s", node.peer_id());
    let mut heard: Vec<f32> = Vec::new();
    let mut buf = vec![0.0f32; rate as usize * 2];
    let start = Instant::now();
    let mut next = 1.0;
    let mut last = None;
    while start.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(50));
        let n = tap.read(&mut buf);
        heard.extend_from_slice(&buf[..n]);
        if start.elapsed().as_secs_f64() >= next {
            next += 1.0;
            let r = exec.reports().into_iter().next().ok_or("no link")?;
            let ms = |f: Option<u32>| f.map_or("-".to_string(), |f| format!("{:.1} ms", f64::from(f) * 1000.0 / f64::from(rate)));
            println!(
                "{:.0} s: {:?}, delay {} (transit {}, buffer {:.1} ms), clock offset {}, clock drift {}, audio drift (trim) {:.0} ppm, lost {}, gaps {}",
                start.elapsed().as_secs_f64(),
                r.state,
                ms(r.delay_frames),
                r.transit_ms.map_or("-".into(), |t| format!("{t:.1} ms")),
                r.buffer_frames as f64 * 1000.0 / f64::from(rate),
                r.clock_offset_ns.map_or("-".into(), |o| format!("{:.3} ms", o as f64 / 1e6)),
                r.clock_drift_ppm.map_or("-".into(), |d| format!("{d:.1} ppm")),
                r.trim_ppm,
                r.lost,
                r.gaps
            );
            last = Some(r);
        }
    }
    let rms = (heard.iter().map(|s| s * s).sum::<f32>() / heard.len().max(1) as f32).sqrt();
    println!("heard {:.1} s, rms {rms:.3}", heard.len() as f64 / 2.0 / f64::from(rate));
    if let Some(path) = wav {
        let f = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        weirdnet_audio_record::wav::write_f32(std::io::BufWriter::new(f), rate, 2, &heard).map_err(|e| e.to_string())?;
        println!("wrote {path}");
    }
    match last.map(|r| r.state) {
        Some(LinkState::Live) => Ok(()),
        Some(LinkState::Denied(why)) => {
            println!("refused: {why}");
            std::process::exit(3)
        }
        other => Err(format!("the link never went live: {other:?}")),
    }
}
