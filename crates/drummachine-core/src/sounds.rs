//! Sounds for the live side: a cache of processed sounds, and a small pool of worker threads that stretch follow-tempo instruments so the
//! interface never waits for a stretch.
//!
//! A sound is cached under the content hash of its source, the render format and the whole chain that made it (plugin ids, versions and
//! parameters, including the follow-tempo stretch with its ratio), so a tempo change only misses for instruments that follow the tempo, and
//! only for a ratio not seen before.
//!
//! [`SoundBank::sound`] never blocks on a stretch. For a follow-tempo instrument whose stretched sound is not ready it returns the last
//! good one for the same audio (or the unstretched sound the first time) and queues the stretch. Stretches for a tempo that was replaced
//! in the meantime are dropped before they start. When everything the latest request waited for has arrived, [`SoundBank::poll_ready`]
//! says so once; the caller builds the scene again, which now hits the cache, and swaps it in. The audio thread never touches any of this.

use crate::content::{ContentRef, ContentStore};
use crate::error::{CoreError, invalid};
use crate::model::{KeyId, Project};
use crate::render::{RenderSpec, decode, follow_ratio, full_chain, plain_chain, sound_parts};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use weirdnet_audio_plugin::{PluginInstance, Registry, apply_chain, chain_cache_key};
use weirdnet_media::waveform::Waveform;

type Key = [u8; 32];

struct Entry {
    wave: Arc<Waveform>,
    bytes: usize,
    used: u64,
}

struct Job {
    key: Key,
    base: Arc<Waveform>,
    chain: Vec<PluginInstance>,
    registry: Registry,
}

#[derive(Default)]
struct State {
    cache: HashMap<Key, Entry>,
    bytes: usize,
    clock: u64,
    queue: VecDeque<Job>,
    inflight: HashSet<Key>,
    needed: HashSet<Key>,
    waiting: HashSet<Key>,
    failed: HashMap<Key, String>,
    ready: bool,
    shutdown: bool,
    last_good: HashMap<KeyId, (ContentRef, Arc<Waveform>)>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    cap_bytes: usize,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn insert(&self, s: &mut State, key: Key, wave: Arc<Waveform>) {
        let bytes = wave.samples().len() * 4;
        s.clock += 1;
        if let Some(old) = s.cache.insert(key, Entry { wave, bytes, used: s.clock }) {
            s.bytes -= old.bytes;
        }
        s.bytes += bytes;
        while s.bytes > self.cap_bytes {
            let oldest = s.cache.iter().filter(|(k, _)| !s.needed.contains(*k) && **k != key).min_by_key(|(_, e)| e.used).map(|(k, _)| *k);
            let Some(k) = oldest else { break };
            if let Some(e) = s.cache.remove(&k) {
                s.bytes -= e.bytes;
            }
        }
    }
}

/// The cache and the workers. Dropping it stops the workers.
pub struct SoundBank {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl SoundBank {
    /// A bank with `threads` workers (at least one) and room for about `cap_bytes` of cached sound.
    pub fn new(threads: usize, cap_bytes: usize) -> SoundBank {
        let shared = Arc::new(Shared { state: Mutex::new(State::default()), wake: Condvar::new(), cap_bytes });
        let workers = (0..threads.max(1))
            .map(|i| {
                let shared = Arc::clone(&shared);
                std::thread::Builder::new().name(format!("dm-stretch-{i}")).spawn(move || work(&shared)).expect("a thread can be spawned")
            })
            .collect();
        SoundBank { shared, workers }
    }

    /// A bank sized for this machine: up to three workers, 256 MB of cache.
    pub fn standard() -> SoundBank {
        let cpus = std::thread::available_parallelism().map_or(2, usize::from);
        SoundBank::new(cpus.saturating_sub(1).clamp(1, 3), 256 << 20)
    }

    /// Starts a new request: what the earlier one still waited for is no longer needed. Call before asking for a project's sounds.
    pub fn begin(&self) {
        let mut s = self.shared.lock();
        s.needed.clear();
        s.waiting.clear();
        s.ready = false;
    }

    /// How many stretched sounds the latest request still waits for.
    pub fn pending(&self) -> usize {
        self.shared.lock().waiting.len()
    }

    /// True once, when everything the latest request waited for has been made (or has failed).
    pub fn poll_ready(&self) -> bool {
        let mut s = self.shared.lock();
        std::mem::take(&mut s.ready)
    }

    /// How many sounds are cached, and about how many bytes they take.
    pub fn cached(&self) -> (usize, usize) {
        let s = self.shared.lock();
        (s.cache.len(), s.bytes)
    }

    /// The sound `key` plays, or `None` for a key with no instrument. An instrument that does not follow the tempo is made here and now (and
    /// cached). One that does is returned from the cache, or as a stand-in while its stretch is made in the background.
    pub fn sound(
        &self,
        project: &Project,
        key: KeyId,
        store: &dyn ContentStore,
        registry: &Registry,
        spec: &RenderSpec,
    ) -> Result<Option<Waveform>, CoreError> {
        let Some((inst, pkey)) = sound_parts(project, key)? else { return Ok(None) };
        let source = {
            let mut h = blake3::Hasher::new();
            h.update(&inst.source.0);
            h.update(&spec.sample_rate.to_le_bytes());
            h.update(&spec.channels.to_le_bytes());
            *h.finalize().as_bytes()
        };
        let chain = full_chain(project, inst, pkey);
        let cache_key = chain_cache_key(registry, &source, &chain)?;
        let follows = follow_ratio(project, inst).is_some();

        {
            let mut s = self.shared.lock();
            if let Some(why) = s.failed.get(&cache_key) {
                return Err(invalid(format!("stretching the sound of key {} failed: {why}", key.0)));
            }
            s.clock += 1;
            let clock = s.clock;
            if let Some(e) = s.cache.get_mut(&cache_key) {
                e.used = clock;
                let wave = Arc::clone(&e.wave);
                if follows {
                    s.last_good.insert(key, (inst.source, Arc::clone(&wave)));
                }
                return Ok(Some((*wave).clone()));
            }
        }

        let base = Arc::new(decode(inst, store, spec)?);
        if !follows {
            let wave = Arc::new(apply_chain(registry, &base, &chain)?);
            let mut s = self.shared.lock();
            self.shared.insert(&mut s, cache_key, Arc::clone(&wave));
            return Ok(Some((*wave).clone()));
        }

        // A follow-tempo sound that is not ready: a stand-in now, the stretch in the background.
        let stand_in = {
            let s = self.shared.lock();
            s.last_good.get(&key).filter(|(src, _)| *src == inst.source).map(|(_, w)| Arc::clone(w))
        };
        let stand_in = match stand_in {
            Some(w) => w,
            None => {
                // The first time: the sound unstretched (the instrument's and the key's chains, no follow-tempo step).
                let plain: Vec<PluginInstance> = plain_chain(inst, pkey);
                let plain_key = chain_cache_key(registry, &source, &plain)?;
                let cached = {
                    let s = self.shared.lock();
                    s.cache.get(&plain_key).map(|e| Arc::clone(&e.wave))
                };
                match cached {
                    Some(w) => w,
                    None => {
                        let w = Arc::new(apply_chain(registry, &base, &plain)?);
                        let mut s = self.shared.lock();
                        self.shared.insert(&mut s, plain_key, Arc::clone(&w));
                        w
                    }
                }
            }
        };
        {
            let mut s = self.shared.lock();
            if let Some(e) = s.cache.get(&cache_key) {
                return Ok(Some((*e.wave).clone())); // a worker finished it just now
            }
            s.needed.insert(cache_key);
            s.waiting.insert(cache_key);
            if s.inflight.insert(cache_key) {
                s.queue.push_back(Job { key: cache_key, base, chain, registry: registry.clone() });
                self.shared.wake.notify_one();
            }
        }
        Ok(Some((*stand_in).clone()))
    }
}

impl Drop for SoundBank {
    fn drop(&mut self) {
        self.shared.lock().shutdown = true;
        self.shared.wake.notify_all();
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

fn work(shared: &Shared) {
    loop {
        let job = {
            let mut s = shared.lock();
            loop {
                if s.shutdown {
                    return;
                }
                match s.queue.pop_front() {
                    Some(job) if s.needed.contains(&job.key) => break job,
                    Some(job) => {
                        s.inflight.remove(&job.key); // a tempo that was replaced before this started
                    }
                    None => s = shared.wake.wait(s).unwrap_or_else(|e| e.into_inner()),
                }
            }
        };
        let result = apply_chain(&job.registry, &job.base, &job.chain);
        let mut s = shared.lock();
        s.inflight.remove(&job.key);
        match result {
            Ok(w) => shared.insert(&mut s, job.key, Arc::new(w)),
            Err(e) => {
                s.failed.insert(job.key, e.to_string());
            }
        }
        if s.waiting.remove(&job.key) && s.waiting.is_empty() {
            s.ready = true;
        }
    }
}
