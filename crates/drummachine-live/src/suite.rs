//! Following the suite's session transport (S4): the session host's `/songnotes/transport` plan
//! (weirdnet-songnotes), in beats, drives this engine through the same [`FollowRun`] the P6e
//! follow-transport uses.
//!
//! The plan says "beat `b` plays at session time `t`, at `bpm`". A drum machine loop starts on a
//! beat, so beat `b` is transport frame `b × frames per beat` (wrapped into the loop). Each segment
//! of the plan becomes a [`Transport::Start`] for the follower, with the session time put on this
//! engine's clock through the songnotes follower's offset. When a segment changes the tempo,
//! [`SuiteFollow::tick`] asks the caller to set the project's tempo first (that renders the new
//! loop), and then starts the follower on the new segment, which relocates if the swap landed off.
use crate::follow::{Action, Transport};
use crate::headless::FollowRun;
use drummachine_core::Live;
use std::time::Instant;
use weirdnet_songnotes::transport::{Segment, TransportFollower};

/// What a tick asks of the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Set the project's tempo to this and give the engine the new loop, then tick again.
    Tempo(f64),
    /// The follower told the engine this.
    Did(Action),
}

/// A drum machine following the session transport.
#[derive(Debug)]
pub struct SuiteFollow {
    /// The P6e follower that moves the engine.
    pub run: FollowRun,
    segment: Option<Segment>,
    bpm: f64,
    rolling: bool,
}

impl SuiteFollow {
    /// Relocates when off by more than `tolerance` frames; the project now plays at `bpm`.
    pub fn new(tolerance: u64, bpm: f64) -> Self {
        SuiteFollow { run: FollowRun::new(tolerance), segment: None, bpm, rolling: false }
    }

    /// The project now plays at `bpm` (set here, not from the plan), so the plan's segment at that tempo needs no change.
    pub fn set_bpm(&mut self, bpm: f64) {
        self.bpm = bpm;
    }

    /// A clock that reads the same as `live`'s engine clock (`Engine::now_ns`), for the songnotes
    /// follower's syncs, which run on another thread.
    pub fn engine_clock(live: &Live) -> impl Fn() -> u64 + Send + Sync + 'static {
        let (base, at) = (live.engine().now_ns(), Instant::now());
        move || base + at.elapsed().as_nanos() as u64
    }

    /// Call every few milliseconds with the songnotes follower (synced on [`Self::engine_clock`]).
    pub fn tick(&mut self, live: &Live, f: &TransportFollower) -> Option<Step> {
        let (plan, offset) = (f.plan()?, f.offset_ns()?);
        let now = live.engine().now_ns();
        let session_now = i128::from(now) + i128::from(offset);
        let message = |m: Transport, run: &mut FollowRun| run.on_message(live, &m, Instant::now());
        if !plan.rolling {
            if self.rolling {
                self.rolling = false;
                self.segment = None;
                message(Transport::Stop { at_ns: session_now.max(0) as u64, master_ns: session_now.max(0) as u64 }, &mut self.run);
            }
            return self.run.tick(live, None).map(Step::Did);
        }
        self.rolling = true;
        let seg = *plan.segments.iter().rev().find(|s| i128::from(s.at_ns) <= session_now).or(plan.segments.first())?;
        if self.segment != Some(seg) {
            if seg.bpm != self.bpm {
                self.bpm = seg.bpm;
                return Some(Step::Tempo(seg.bpm));
            }
            self.segment = Some(seg);
            let rate = live.timing().sample_rate.max(1);
            let frame = (seg.beat * f64::from(rate) * 60.0 / seg.bpm).round().max(0.0) as u64;
            message(Transport::Start { at_ns: seg.at_ns, frame, master_ns: session_now.max(0) as u64 }, &mut self.run);
        }
        self.run.tick(live, None).map(Step::Did)
    }
}
