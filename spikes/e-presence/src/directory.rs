//! The presence directory: signed records in memory, paged reads, abuse controls.
//! This is the prototype of the design in collab question 30. Spike code, not shipped.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ops::Bound;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use weirdnet_net::{Keypair, PublicKey};
use weirdnet_service::{Access, Admitted, Service, ServiceError};

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Online,
    Away,
    Busy,
}

/// What a node publishes: base presence only. No status line, last seen or project name.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Presence {
    pub key: Vec<u8>,
    pub name: String,
    pub status: Status,
    pub seq: u64,
    pub issued_ms: i64,
    pub expires_ms: i64,
    pub withdrawn: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signed {
    pub rec: Presence,
    pub sig: Vec<u8>,
}

fn payload(p: &Presence) -> Vec<u8> {
    let mut v = b"songnotes-presence/1\0".to_vec();
    v.extend(serde_json::to_vec(p).unwrap());
    v
}

impl Signed {
    pub fn sign(kp: &Keypair, name: &str, status: Status, seq: u64, ttl_ms: i64, withdrawn: bool) -> Signed {
        let now = now_ms();
        let rec =
            Presence { key: kp.public().encode_protobuf(), name: name.into(), status, seq, issued_ms: now, expires_ms: now + ttl_ms, withdrawn };
        let sig = kp.sign(&payload(&rec)).unwrap();
        Signed { rec, sig }
    }

    pub fn verify(&self) -> bool {
        PublicKey::try_decode_protobuf(&self.rec.key).map(|pk| pk.verify(&payload(&self.rec), &self.sig)).unwrap_or(false)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Req {
    Publish(Signed),
    Page { after: Option<Vec<u8>>, limit: u32 },
    Count,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Resp {
    Ok,
    Page { items: Vec<Signed>, next: Option<Vec<u8>> },
    Count(usize),
}

pub struct Config {
    pub max_ttl_ms: i64,
    pub max_skew_ms: i64,
    pub publishes_per_minute: usize,
    pub max_name_bytes: usize,
    pub max_page: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config { max_ttl_ms: 120_000, max_skew_ms: 30_000, publishes_per_minute: 6, max_name_bytes: 64, max_page: 500 }
    }
}

#[derive(Default)]
struct Inner {
    recs: BTreeMap<Vec<u8>, Signed>,
    bans: HashSet<Vec<u8>>,
    hits: HashMap<Vec<u8>, VecDeque<Instant>>,
    last_sweep: Option<Instant>,
}

pub struct Directory {
    cfg: Config,
    inner: Mutex<Inner>,
}

fn refuse(code: &str) -> ServiceError {
    ServiceError::App { code: code.into(), message: code.into() }
}

impl Directory {
    pub fn new(cfg: Config) -> Self {
        Directory { cfg, inner: Mutex::new(Inner::default()) }
    }

    pub fn ban(&self, key: &[u8]) {
        let mut i = self.inner.lock().unwrap();
        i.bans.insert(key.to_vec());
        i.recs.remove(key);
    }

    fn sweep(i: &mut Inner, now: i64) {
        if i.last_sweep.is_some_and(|t| t.elapsed() < Duration::from_secs(5)) {
            return;
        }
        i.last_sweep = Some(Instant::now());
        i.recs.retain(|_, s| s.rec.expires_ms > now);
        i.hits.retain(|_, h| h.back().is_some_and(|t| t.elapsed() < Duration::from_secs(60)));
    }

    pub fn publish(&self, s: Signed) -> Result<(), ServiceError> {
        let now = now_ms();
        let r = &s.rec;
        if r.name.len() > self.cfg.max_name_bytes || r.key.len() > 80 || s.sig.len() > 80 {
            return Err(refuse("too-large"));
        }
        if r.expires_ms <= now || r.expires_ms - r.issued_ms > self.cfg.max_ttl_ms || r.issued_ms > now + self.cfg.max_skew_ms {
            return Err(refuse("bad-time"));
        }
        // Verify before anything keyed by the identity, so a forger cannot spend someone else's rate limit.
        if !s.verify() {
            return Err(refuse("bad-signature"));
        }
        let mut i = self.inner.lock().unwrap();
        if i.bans.contains(&r.key) {
            return Err(refuse("banned"));
        }
        let hits = i.hits.entry(r.key.clone()).or_default();
        while hits.front().is_some_and(|t| t.elapsed() > Duration::from_secs(60)) {
            hits.pop_front();
        }
        if hits.len() >= self.cfg.publishes_per_minute {
            return Err(refuse("rate-limited"));
        }
        hits.push_back(Instant::now());
        if i.recs.get(&r.key).is_some_and(|old| old.rec.seq >= r.seq) {
            return Err(refuse("stale-seq"));
        }
        i.recs.insert(r.key.clone(), s);
        Self::sweep(&mut i, now);
        Ok(())
    }

    pub fn page(&self, after: Option<Vec<u8>>, limit: u32) -> (Vec<Signed>, Option<Vec<u8>>) {
        let now = now_ms();
        let limit = limit.clamp(1, self.cfg.max_page) as usize;
        let mut i = self.inner.lock().unwrap();
        Self::sweep(&mut i, now);
        let from = after.map_or(Bound::Unbounded, Bound::Excluded);
        let mut items = Vec::new();
        let mut more = false;
        for (_, s) in i.recs.range((from, Bound::Unbounded)) {
            if s.rec.withdrawn || s.rec.expires_ms <= now {
                continue;
            }
            if items.len() == limit {
                more = true;
                break;
            }
            items.push(s.clone());
        }
        let next = if more { items.last().map(|s| s.rec.key.clone()) } else { None };
        (items, next)
    }

    pub fn count(&self) -> usize {
        let now = now_ms();
        self.inner.lock().unwrap().recs.values().filter(|s| !s.rec.withdrawn && s.rec.expires_ms > now).count()
    }
}

pub struct DirService(pub std::sync::Arc<Directory>);

impl Service for DirService {
    type Request = Req;
    type Response = Resp;

    fn access(&self, request: &Req) -> Access {
        Access::new(match request {
            Req::Publish(_) => "presence.publish",
            _ => "presence.read",
        })
    }

    async fn call(&self, _who: Admitted, request: Req) -> Result<Resp, ServiceError> {
        match request {
            Req::Publish(s) => self.0.publish(s).map(|_| Resp::Ok),
            Req::Page { after, limit } => {
                let (items, next) = self.0.page(after, limit);
                Ok(Resp::Page { items, next })
            }
            Req::Count => Ok(Resp::Count(self.0.count())),
        }
    }
}
