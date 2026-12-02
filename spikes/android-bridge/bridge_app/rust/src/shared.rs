use std::sync::atomic::{AtomicI64, AtomicU32, AtomicU64};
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
    // Spike 7 (touch to sound). All times are CLOCK_MONOTONIC nanoseconds, the clock Android's input events and Rust's Instant use.
    pub tap_seq: AtomicU64,
    pub tap_event_ns: AtomicI64,
    pub tap_enter_ns: AtomicU64,
    pub done_seq: AtomicU64,
    pub done_callback_ns: AtomicU64,
    pub done_buffer_ns: AtomicU64,
}

/// CLOCK_MONOTONIC in nanoseconds. Allocation-free, so the audio callback may call it.
pub fn mono_ns() -> u64 {
    let mut ts = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: `ts` is a valid out-pointer for the duration of the call and CLOCK_MONOTONIC is always available.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as u64 * 1_000_000_000 + ts.tv_nsec as u64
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
