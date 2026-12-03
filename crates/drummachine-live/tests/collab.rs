//! C5: the drum machine as a stage app. A stand-in collab app (the real one is tested in its own
//! repo) answers on the local channel; the drum machine's gates follow the host's view, then the
//! stored certificate once the collab app is gone, and Open in Collab asks the running app.
use drummachine_live::collab::{CollabMode, Opened};
use drummachine_live::{LiveNet, NetConfig};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use weirdnet_net::{DiscoveryMode, Handler, Node, NodeConfig, PeerId, WEIRDNET};
use weirdnet_service::SessionOptions;
use weirdnet_service::net::Server;
use weirdnet_songnotes::local::{self, ControlService, Entry, LocalView, Registry, Req, Resp};
use weirdnet_songnotes::stage::{CERT_TTL_MS, Cert, Gate, Source};
use weirdnet_songnotes::{Decision, Explained, Keypair, Panel, Permission, Person, ProjectId, ProjectView, RoleId, Standing, Step, UserId, perm};

struct H;
impl Handler<String, String> for H {
    fn request(&self, _: &PeerId, q: String) -> String {
        q
    }
}

fn now() -> i64 {
    weirdnet_songnotes::live::service::now_ms()
}

fn view(host: &UserId, me: &UserId) -> ProjectView {
    let right = |p: &str, d| Explained { who: me.clone(), permission: Permission::new(p), decision: d, chain: vec![Step::DefaultDeny] };
    ProjectView {
        project: ProjectId::new("p1"),
        title: "Jam".into(),
        host: host.clone(),
        standing: Standing::Member(RoleId::new("engineer")),
        people: vec![
            Person { user: host.clone(), role: RoleId::new("host"), apps: vec![] },
            Person { user: me.clone(), role: RoleId::new("engineer"), apps: vec![] },
        ],
        audit: vec![],
        consent_requests: vec![],
        grants: vec![],
        rights: vec![right(perm::PROJECT_EDIT, Decision::Denied), right(perm::STREAM_PUBLISH, Decision::Allowed)],
        at_ms: now(),
    }
}

#[test]
fn gates_follow_the_collab_app_then_the_stored_certificate() {
    let dir = std::env::temp_dir().join(format!("dm-collab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let reg = Registry::open(&dir.join("reg")).unwrap();
    let store = dir.join("stage.json");

    // the stand-in collab app: the user's key signs nothing here, the host's key signs the certificate
    let rt = tokio::runtime::Runtime::new().unwrap();
    let _g = rt.enter();
    let user = Keypair::generate_ed25519();
    let host = Keypair::generate_ed25519();
    let me = UserId::of_keypair(&user);
    let cfg = NodeConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".parse().unwrap()], discovery: DiscoveryMode::Disabled, ..Default::default() };
    let node = Arc::new(Node::start(&WEIRDNET, user.clone(), cfg, Arc::new(H)).unwrap());
    let seen: Arc<Mutex<Vec<Req>>> = Arc::default();
    let (s2, m2) = (seen.clone(), me.clone());
    let svc = ControlService::new(Registry::open(&dir.join("reg")).unwrap(), move |_peer: String, r: Req| {
        let (seen, host, me) = (s2.clone(), host.clone(), m2.clone());
        async move {
            seen.lock().unwrap().push(r.clone());
            match r {
                Req::View { .. } => {
                    let v = view(&UserId::of_keypair(&host), &me);
                    let cert = Cert::issue(&host, &v, &me, now(), CERT_TTL_MS).ok();
                    Resp::View(Box::new(LocalView { me, view: v, cert }))
                }
                Req::Talking { project } => Resp::Talking(project == "p1"),
                _ => Resp::Done,
            }
        }
    });
    let server = Server::builder(&node).service(&local::protocol(), svc, Arc::new(local::authorizer()), SessionOptions::default()).start().unwrap();
    let mut addrs = vec![];
    for _ in 0..100 {
        addrs = node.reachable_addrs().into_iter().filter(|a| a.contains("/127.0.0.1/")).collect();
        if !addrs.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let ce = Entry {
        instance: "collab-1".into(),
        app: local::COLLAB_APP.into(),
        pid: std::process::id(),
        peer: node.peer_id().to_string(),
        addrs,
        since_ms: 1,
    };
    let collab_entry = reg.register(&ce).unwrap();
    drop(_g);

    // the drum machine: its own key, listed in the registry
    let net = LiveNet::start(Keypair::generate_ed25519(), &NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false }).unwrap();
    for _ in 0..100 {
        if !net.addrs().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut dm = CollabMode::with_registry("weirdnet-songnotes://collab/p1/stage", Some(store.clone()), Some(reg.clone())).unwrap();
    assert!(matches!(dm.gate(perm::PROJECT_EDIT), Gate::Locked { .. }), "locked before any answer");
    dm.register(&net).unwrap();
    for _ in 0..200 {
        dm.tick(&net);
        if dm.source() == Source::Host {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dm.source(), Source::Host);
    assert!(matches!(dm.gate(perm::PROJECT_EDIT), Gate::Locked { .. }), "an engineer does not edit the project");
    assert_eq!(dm.gate(perm::STREAM_PUBLISH), Gate::Allowed);
    assert!(dm.status_line(now()).contains("engineer"), "{}", dm.status_line(now()));
    let strip = dm.strip();
    assert_eq!((strip.len(), strip[0].me), (2, true));
    assert_eq!(dm.open(&net, Panel::People), Opened::Asked);
    assert!(seen.lock().unwrap().iter().any(|r| matches!(r, Req::Open { link } if link.ends_with("/p1/people"))));
    assert!(store.exists(), "the certificate is stored");
    // ducking: the collab app says someone talks in p1
    for _ in 0..100 {
        dm.tick(&net);
        if dm.talking() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(dm.talking(), "the drum machine hears that someone talks");

    // the collab app closes; a drum machine started now decides from the stored certificate
    drop(server);
    drop(collab_entry);
    let later = CollabMode::with_registry("p1", Some(store.clone()), Some(reg.clone())).unwrap();
    assert_eq!(later.source(), Source::Stored);
    assert!(matches!(later.gate(perm::PROJECT_EDIT), Gate::Locked { .. }));
    assert_eq!(later.gate(perm::STREAM_PUBLISH), Gate::Allowed);
    // an edited certificate file is refused: everything locks
    let text = std::fs::read_to_string(&store).unwrap().replace("\"Denied\"", "\"Allowed\"");
    std::fs::write(&store, text).unwrap();
    let forged = CollabMode::with_registry("p1", Some(store.clone()), Some(reg.clone())).unwrap();
    assert_eq!(forged.source(), Source::None);
    assert!(matches!(forged.gate(perm::PROJECT_EDIT), Gate::Locked { .. }));
    let _ = std::fs::remove_dir_all(&dir);
}
