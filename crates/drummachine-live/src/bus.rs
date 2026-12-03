//! The audio side of listen-along, safe on the audio thread: a wrapper around the engine's render callback that copies the master out
//! into a ring (the tap, read by the network side to stream it) and adds samples from another ring (the mix, filled by a subscription
//! to someone else's master out). No locks and no allocation in the callback.

use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The engine's render callback: fills an interleaved block.
pub type Render = Box<dyn FnMut(&mut [f32]) + Send>;

/// Counters and switches shared by the audio thread and the network side.
#[derive(Default)]
pub struct Shared {
    /// Copy the master out into the tap.
    pub tap_on: AtomicBool,
    /// Play what arrives in the mix.
    pub listening: AtomicBool,
    /// Samples the tap could not hold (the network side was late).
    pub tap_dropped: AtomicU64,
    /// Times the mix ran dry while listening.
    pub underruns: AtomicU64,
    /// Samples played from the mix.
    pub played: AtomicU64,
    /// Samples rendered in all (the audio clock).
    pub rendered: AtomicU64,
}

/// The network side's ends of the rings.
pub struct Ends {
    /// The master out, interleaved, while [`Shared::tap_on`].
    pub tap: Consumer<f32>,
    /// Samples to play, interleaved, while [`Shared::listening`].
    pub mix: Producer<f32>,
    pub shared: Arc<Shared>,
    pub sample_rate: u32,
    pub channels: u16,
}

/// How much arrives before the mix starts playing, and again after it ran dry.
pub const PREBUFFER_MS: u32 = 40;

/// Wrap `render` for `sample_rate` and `channels`. The rings hold two seconds each.
pub fn wrap(mut render: Render, sample_rate: u32, channels: u16) -> (Render, Ends) {
    let cap = sample_rate as usize * channels as usize * 2;
    let (mut tap_p, tap_c) = RingBuffer::<f32>::new(cap);
    let (mix_p, mut mix_c) = RingBuffer::<f32>::new(cap);
    let shared = Arc::new(Shared::default());
    let s = shared.clone();
    let prebuffer = (sample_rate * PREBUFFER_MS / 1000) as usize * channels as usize;
    let mut started = false;
    let wrapped: Render = Box::new(move |out: &mut [f32]| {
        render(out);
        s.rendered.fetch_add(out.len() as u64, Ordering::Relaxed);
        if s.tap_on.load(Ordering::Relaxed) {
            let n = out.len().min(tap_p.slots());
            if let Ok(chunk) = tap_p.write_chunk_uninit(n) {
                chunk.fill_from_iter(out[..n].iter().copied());
            }
            if n < out.len() {
                s.tap_dropped.fetch_add((out.len() - n) as u64, Ordering::Relaxed);
            }
        }
        if !s.listening.load(Ordering::Relaxed) {
            started = false;
            let n = mix_c.slots();
            if let Ok(c) = mix_c.read_chunk(n) {
                c.commit_all();
            }
            return;
        }
        if !started {
            if mix_c.slots() < prebuffer {
                return;
            }
            started = true;
        }
        let n = out.len().min(mix_c.slots());
        if let Ok(c) = mix_c.read_chunk(n) {
            let (a, b) = c.as_slices();
            for (o, v) in out.iter_mut().zip(a.iter().chain(b.iter())) {
                *o += *v;
            }
            c.commit_all();
        }
        s.played.fetch_add(n as u64, Ordering::Relaxed);
        if n < out.len() {
            s.underruns.fetch_add(1, Ordering::Relaxed);
            started = false;
        }
    });
    (wrapped, Ends { tap: tap_c, mix: mix_p, shared, sample_rate, channels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tap_copies_and_the_mix_adds_after_the_prebuffer() {
        let (mut r, mut e) = wrap(Box::new(|o: &mut [f32]| o.fill(0.25)), 1000, 1);
        let mut out = vec![0.0; 10];
        r(&mut out);
        assert_eq!(e.tap.slots(), 0, "the tap is off by default");
        e.shared.tap_on.store(true, Ordering::Relaxed);
        r(&mut out);
        assert_eq!(e.tap.slots(), 10);
        e.shared.listening.store(true, Ordering::Relaxed);
        for _ in 0..30 {
            e.mix.push(0.5).unwrap();
        }
        r(&mut out);
        assert!(out.iter().all(|v| (*v - 0.25).abs() < 1e-6), "30 samples is under the 40 ms prebuffer");
        for _ in 0..30 {
            e.mix.push(0.5).unwrap();
        }
        r(&mut out);
        assert!(out.iter().all(|v| (*v - 0.75).abs() < 1e-6), "mixed in once enough arrived");
        assert_eq!(e.shared.played.load(Ordering::Relaxed), 10);
    }
}
