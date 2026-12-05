//! Two drum machines on loopback: one hosts, one joins read-only, follows the project and its
//! sounds, and becomes host when the first one leaves.
use drummachine_core::content::{ContentStore, MemoryStore};
use drummachine_core::starter::starter_project;
use drummachine_live::{Incoming, LiveNet, NetConfig, sounds_of};
use std::time::{Duration, Instant};
use weirdnet_net::Keypair;
use weirdnet_songnotes::live::LiveEvent;

fn net() -> LiveNet {
    let cfg = NetConfig { listen: vec!["/ip4/127.0.0.1/tcp/0".into()], discovery: false };
    let n = LiveNet::start(Keypair::generate_ed25519(), &cfg).unwrap();
    let t = Instant::now();
    while n.addrs().is_empty() {
        assert!(t.elapsed() < Duration::from_secs(5), "no address");
        std::thread::sleep(Duration::from_millis(20));
    }
    n
}

fn wait(n: &LiveNet, what: &str, mut f: impl FnMut(&Incoming) -> bool) -> Incoming {
    let t = Instant::now();
    loop {
        for i in n.poll() {
            if f(&i) {
                return i;
            }
        }
        assert!(t.elapsed() < Duration::from_secs(15), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn join_follow_sounds_and_take_over() {
    let mut store = MemoryStore::new();
    let mut project = starter_project(&mut store).unwrap();
    let sounds: Vec<Vec<u8>> = sounds_of(&project).iter().map(|r| store.get(r).unwrap()).collect();
    assert!(!sounds.is_empty());
    let (h, m) = (net(), net());
    let link = h.host("jam", &project, sounds, true).unwrap();
    assert!(link.starts_with("weirdnet-songnotes://"), "{link}");
    m.join(&link).unwrap();
    wait(&m, "waiting", |i| matches!(i, Incoming::Event(LiveEvent::Waiting)));
    let me = m.me();
    let t = Instant::now();
    while h.approve(&me).is_err() {
        assert!(t.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    }
    let Incoming::Project(p, bytes) = wait(&m, "the project", |i| matches!(i, Incoming::Project(..))) else { unreachable!() };
    assert_eq!(p.instruments.len(), project.instruments.len());
    assert_eq!(bytes.len(), sounds_of(&project).len(), "every sound arrives");
    assert!(!m.is_host());

    // the host's change arrives
    project.name = "Jam two".into();
    assert!(h.publish(&project, |r| store.get(r).ok()).is_some());
    let Incoming::Project(p, _) = wait(&m, "the change", |i| matches!(i, Incoming::Project(..))) else { unreachable!() };
    assert_eq!(p.name, "Jam two");

    // the loop bank and the arrangement (R2b) travel with the project
    let id = project.save_loop("Verse").unwrap();
    project.arrange(id, None).unwrap();
    project.arrange(id, Some(3)).unwrap();
    assert!(h.publish(&project, |r| store.get(r).ok()).is_some());
    let Incoming::Project(p, _) = wait(&m, "the bank", |i| matches!(i, Incoming::Project(p, _) if !p.bank.is_empty())) else { unreachable!() };
    assert_eq!(p.bank, project.bank);
    assert_eq!(p.arrangement, project.arrangement);
    assert_eq!(p.arrangement.clips[1].bar(), 3);

    // the host leaves and the member takes over
    std::thread::sleep(Duration::from_millis(1200));
    h.leave();
    wait(&m, "becoming host", |i| matches!(i, Incoming::Event(LiveEvent::BecameHost)));
    assert!(m.is_host());
}

#[test]
fn a_kicked_member_is_out() {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let (h, m) = (net(), net());
    let link = h.host("jam", &project, vec![], true).unwrap();
    m.join(&link).unwrap();
    wait(&m, "waiting", |i| matches!(i, Incoming::Event(LiveEvent::Waiting)));
    h.approve(&m.me()).unwrap();
    wait(&m, "joined", |i| matches!(i, Incoming::Event(LiveEvent::Updated(_))));
    h.kick(&m.me()).unwrap();
    wait(&m, "ended", |i| matches!(i, Incoming::Event(LiveEvent::Ended(_))));
}

#[test]
fn a_lost_host_is_replaced_by_the_standby() {
    let mut store = MemoryStore::new();
    let project = starter_project(&mut store).unwrap();
    let sounds: Vec<Vec<u8>> = sounds_of(&project).iter().map(|r| store.get(r).unwrap()).collect();
    let (h, m) = (net(), net());
    let link = h.host("jam", &project, sounds, true).unwrap();
    m.join(&link).unwrap();
    wait(&m, "waiting", |i| matches!(i, Incoming::Event(LiveEvent::Waiting)));
    h.approve(&m.me()).unwrap();
    wait(&m, "the project", |i| matches!(i, Incoming::Project(..)));
    // the standby handover reaches the member on its next pulls, then the host vanishes
    std::thread::sleep(Duration::from_millis(1500));
    drop(h);
    wait(&m, "becoming host", |i| matches!(i, Incoming::Event(LiveEvent::BecameHost)));
    assert!(m.is_host());
}
