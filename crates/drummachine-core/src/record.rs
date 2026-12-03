//! Recording one pass: pad presses become hits.
//!
//! A [`Recorder`] collects presses and releases of one trip around the loop. Each press is stored as a hit with its raw tick (`raw_at`) and
//! the tick it snaps to (`at`); a gate key's release gives the hit its length. [`Recorder::finish`] returns the hits of the new pass: the
//! base the recording was built on plus the new hits (overdub), or the base with the pressed keys' own hits cleared first (replace).
//!
//! This runs on the control thread. The audio thread never sees a recorder: it plays the ticks the scene holds, and the new pass plays from
//! the next trip around the loop.

use crate::model::{Hit, KeyId};
use crate::quantize::{Quantize, snap, snap_length};
use crate::time::Tick;
use std::collections::{BTreeMap, BTreeSet};

/// What a recording does to the hits already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecordMode {
    /// Adds the new hits to the base (the default).
    #[default]
    Overdub,
    /// Clears the base's hits on every key pressed during the pass, then adds the new ones.
    Replace,
}

/// One pass being recorded.
#[derive(Debug, Clone)]
pub struct Recorder {
    mode: RecordMode,
    loop_ticks: Tick,
    quantize: Quantize,
    base: Vec<Hit>,
    hits: Vec<Hit>,
    /// Keys held now, with the index of their hit and whether they are gates.
    open: BTreeMap<KeyId, (usize, bool)>,
    touched: BTreeSet<KeyId>,
}

impl Recorder {
    /// A recorder for a loop of `loop_ticks`, building on `base` (the hits of the pass or loop that plays while recording).
    pub fn new(mode: RecordMode, base: Vec<Hit>, loop_ticks: Tick, quantize: Quantize) -> Recorder {
        Recorder { mode, loop_ticks, quantize, base, hits: Vec::new(), open: BTreeMap::new(), touched: BTreeSet::new() }
    }

    /// How many hits were recorded so far.
    pub fn recorded(&self) -> usize {
        self.hits.len()
    }

    /// What the recording builds on.
    pub fn base(&self) -> &[Hit] {
        &self.base
    }

    /// Adds finished hits (a saved loop put into the recording, R2b): kept like pressed ones, cut at the loop's end, and they
    /// count as recorded, so the trip is not dropped as empty.
    pub fn add(&mut self, hits: &[Hit]) {
        self.hits.extend(
            hits.iter().filter(|h| h.at < self.loop_ticks).map(|h| Hit { length: h.length.map(|l| l.min(self.loop_ticks - h.at).max(1)), ..*h }),
        );
    }

    /// The loop's length in ticks.
    pub fn loop_ticks(&self) -> Tick {
        self.loop_ticks
    }

    /// A key went down at `raw` (a tick inside the loop). `gate` keys keep the time until their release as the hit's length.
    pub fn press(&mut self, key: KeyId, raw: Tick, gate: bool) {
        if self.open.contains_key(&key) {
            return; // a repeat of a held key
        }
        let raw = raw.min(self.loop_ticks.saturating_sub(1));
        let snapped = snap(raw, &self.quantize, self.loop_ticks);
        self.touched.insert(key);
        self.hits.push(Hit { key, at: snapped.tick, raw_at: Some(raw), length: None });
        self.open.insert(key, (self.hits.len() - 1, gate));
    }

    /// A key went up at `raw`. A gate key's hit gets the held time as its length (at least one tick, at most to the loop's end); a
    /// release in the next trip around the loop is cut at the loop's end by [`Recorder::finish`].
    pub fn release(&mut self, key: KeyId, raw: Tick) {
        let Some((index, gate)) = self.open.remove(&key) else { return };
        if !gate {
            return;
        }
        let hit = self.hits[index];
        let start = hit.raw_at.unwrap_or(hit.at);
        // A release before the press means the key was held past the loop's end: the hit runs to the end.
        let held = if raw > start { raw - start } else { self.loop_ticks - start };
        self.hits[index].length = Some(self.length_of(hit.at, held));
    }

    fn length_of(&self, at: Tick, held: Tick) -> Tick {
        let len = snap_length(held.max(1), &self.quantize);
        len.min(self.loop_ticks - at).max(1)
    }

    /// Ends the pass and returns its hits, sorted by time. Keys still held run to the loop's end.
    pub fn finish(mut self) -> Vec<Hit> {
        let open: Vec<(KeyId, (usize, bool))> = self.open.iter().map(|(k, v)| (*k, *v)).collect();
        for (_, (index, gate)) in open {
            if gate {
                let hit = self.hits[index];
                let held = self.loop_ticks - hit.raw_at.unwrap_or(hit.at);
                self.hits[index].length = Some(self.length_of(hit.at, held));
            }
        }
        let mut out: Vec<Hit> = match self.mode {
            RecordMode::Overdub => self.base,
            RecordMode::Replace => self.base.into_iter().filter(|h| !self.touched.contains(&h.key)).collect(),
        };
        for h in self.hits {
            // The same key on the same tick twice is one hit.
            if let Some(existing) = out.iter_mut().find(|o| o.key == h.key && o.at == h.at) {
                *existing = h;
            } else {
                out.push(h);
            }
        }
        out.sort_by_key(|h| (h.at, h.key));
        out
    }
}

/// Moves each uncommitted hit of `hits` to the snap of its raw tick under `quantize`, and a gate's length with it. Committed hits (no
/// raw tick) stay. Returns how many hits moved.
pub fn requantize(hits: &mut [Hit], quantize: &Quantize, loop_ticks: Tick) -> usize {
    let mut moved = 0;
    for h in hits {
        let Some(raw) = h.raw_at else { continue };
        let at = snap(raw.min(loop_ticks.saturating_sub(1)), quantize, loop_ticks).tick;
        if at != h.at {
            moved += 1;
            h.at = at;
        }
        if let Some(len) = h.length {
            h.length = Some(snap_length(len, quantize).min(loop_ticks - h.at).max(1));
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quantize::Grid;

    const LOOP: Tick = 3_840;
    const K: KeyId = KeyId(0);
    const S: KeyId = KeyId(1);

    fn rec(mode: RecordMode, base: Vec<Hit>) -> Recorder {
        Recorder::new(mode, base, LOOP, Quantize::default())
    }

    #[test]
    fn presses_snap_to_the_grid_and_keep_their_raw_tick() {
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 130, false);
        r.release(K, 200);
        r.press(S, 1_000, false);
        let hits = r.finish();
        assert_eq!(hits.len(), 2);
        assert_eq!((hits[0].key, hits[0].at, hits[0].raw_at, hits[0].length), (K, 240, Some(130), None));
        assert_eq!((hits[1].at, hits[1].raw_at), (960, Some(1_000)));
    }

    #[test]
    fn snap_off_keeps_the_raw_tick() {
        let q = Quantize { enabled: false, ..Quantize::default() };
        let mut r = Recorder::new(RecordMode::Overdub, vec![], LOOP, q);
        r.press(K, 133, false);
        assert_eq!(r.finish()[0].at, 133);
    }

    #[test]
    fn a_press_just_before_the_end_wraps_to_the_start() {
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 3_800, false);
        let h = r.finish();
        assert_eq!((h[0].at, h[0].raw_at), (0, Some(3_800)));
    }

    #[test]
    fn a_repeated_press_of_a_held_key_is_ignored() {
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 0, false);
        r.press(K, 50, false);
        assert_eq!(r.recorded(), 1);
    }

    #[test]
    fn a_gate_key_records_its_held_length_raw_by_default() {
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 500, true);
        r.release(K, 1_000);
        let h = r.finish();
        assert_eq!((h[0].at, h[0].length), (480, Some(500)));
    }

    #[test]
    fn snap_length_rounds_a_gate_to_whole_steps() {
        let q = Quantize { snap_length: true, grid: Grid::Sixteenth, ..Quantize::default() };
        let mut r = Recorder::new(RecordMode::Overdub, vec![], LOOP, q);
        r.press(K, 0, true);
        r.release(K, 100);
        r.press(S, 960, true);
        r.release(S, 960 + 500);
        let h = r.finish();
        assert_eq!(h[0].length, Some(240), "at least one step");
        assert_eq!(h[1].length, Some(480));
    }

    #[test]
    fn a_gate_held_past_the_loop_end_is_cut_there() {
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 3_000, true);
        r.release(K, 200); // released in the next trip: the release tick is before the press
        let h = r.finish();
        assert_eq!((h[0].at, h[0].length), (3_120, Some(720)), "cut at the loop end");
        let mut r = rec(RecordMode::Overdub, vec![]);
        r.press(K, 3_000, true);
        let h = r.finish();
        assert_eq!(h[0].length, Some(720), "a key still held at the end runs to it");
    }

    #[test]
    fn overdub_adds_to_the_base() {
        let base = vec![Hit::new(K, 0), Hit::new(K, 960)];
        let mut r = rec(RecordMode::Overdub, base);
        r.press(S, 960, false);
        let h = r.finish();
        assert_eq!(h.len(), 3);
        assert_eq!(h.iter().filter(|x| x.key == K).count(), 2);
    }

    #[test]
    fn replace_clears_the_pressed_keys_only() {
        let base = vec![Hit::new(K, 0), Hit::new(K, 960), Hit::new(S, 480)];
        let mut r = rec(RecordMode::Replace, base);
        r.press(K, 240, false);
        let h = r.finish();
        assert_eq!(h.iter().filter(|x| x.key == K).map(|x| x.at).collect::<Vec<_>>(), vec![240]);
        assert!(h.iter().any(|x| x.key == S && x.at == 480), "an untouched key keeps its hits");
    }

    #[test]
    fn a_hit_on_the_same_key_and_tick_is_one_hit() {
        let mut r = rec(RecordMode::Overdub, vec![Hit::new(K, 240)]);
        r.press(K, 250, false);
        let h = r.finish();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].raw_at, Some(250), "the new press replaces it");
    }

    #[test]
    fn the_result_is_sorted() {
        let mut r = rec(RecordMode::Overdub, vec![Hit::new(S, 2_000)]);
        r.press(K, 1_000, false);
        r.press(S, 100, false);
        let ats: Vec<Tick> = r.finish().iter().map(|h| h.at).collect();
        assert!(ats.windows(2).all(|w| w[0] <= w[1]), "{ats:?}");
    }

    #[test]
    fn requantize_moves_uncommitted_hits_from_their_raw_ticks() {
        let mut hits = vec![Hit { key: K, at: 240, raw_at: Some(130), length: None }, Hit { key: K, at: 480, raw_at: None, length: None }];
        let eighth = Quantize { grid: Grid::Eighth, ..Quantize::default() };
        assert_eq!(requantize(&mut hits, &eighth, LOOP), 1);
        assert_eq!(hits[0].at, 0, "130 is nearest to 0 on an eighth grid");
        assert_eq!(hits[1].at, 480, "a committed hit stays");
        let off = Quantize { enabled: false, ..Quantize::default() };
        requantize(&mut hits, &off, LOOP);
        assert_eq!(hits[0].at, 130, "the raw tick comes back");
    }
}
