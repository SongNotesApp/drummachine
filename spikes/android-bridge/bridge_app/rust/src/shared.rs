use std::sync::atomic::{AtomicU32, AtomicU64};
use std::sync::{Arc, Mutex, OnceLock};

/// Counters shared between the audio callback and the rest of the app. Kept out of `api` so the bridge ignores it.
#[derive(Default)]
pub struct Shared {
    pub callbacks: AtomicU64,
    pub interval_sum_ns: AtomicU64,
    pub interval_max_ns: AtomicU64,
    pub frames_min: AtomicU32,
    pub frames_max: AtomicU32,
    pub latency_ns: AtomicU64,
    pub xruns: AtomicU32,
    pub status: Mutex<String>,
}

pub static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();

/// Creates the shared state once; None if it already exists.
pub fn init() -> Option<Arc<Shared>> {
    let s = Arc::new(Shared::default());
    s.frames_min.store(u32::MAX, std::sync::atomic::Ordering::Relaxed);
    SHARED.set(s.clone()).ok().map(|_| s)
}

pub fn get() -> Option<&'static Arc<Shared>> {
    SHARED.get()
}
