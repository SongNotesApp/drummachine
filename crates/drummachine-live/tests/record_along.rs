//! P6d on a manual clock with a simulated network: a dry take as a stamped recorded stream lines up exactly on another loop, live
//! frames carry loop markers and land whole bars later, and recording someone else's stream needs stream.record and their consent.
use drummachine_live::align::{Mode, Source};
use drummachine_live::consent::{Refusal, may_record};
use drummachine_live::stage::{Grid, LoopMarker, StageKind, StageStreamMeta, frame_meta, marker_of, take_stream};
use weirdnet_audio_stream::{Frame, FrameSource};
use weirdnet_songnotes::perm::*;
use weirdnet_songnotes::*;

const T: i64 = 1_800_000_000_000;

fn meta(lineage: Vec<String>) -> StageStreamMeta {
    StageStreamMeta {
        app: "drummachine".into(),
        project: "p".into(),
        tempo_bpm: 120.0,
        beats_per_bar: 4,
        loop_bars: 2,
        loop_ticks: 7680,
        kind: StageKind::Dry,
        lineage,
        start_tick: None,
    }
}

fn l_grid_check() -> Grid {
    Grid { loop_frames: 176_400, loop_ticks: 7680, loop_bars: 2 }
}

#[test]
fn a_dry_take_lines_up_exactly_on_a_listener_at_another_sample_rate() {
    // the sender: 48 kHz, a two-bar loop at 120 BPM is 4 s; the take starts on bar 2 (tick 3840)
    let s_grid = Grid { loop_frames: 192_000, loop_ticks: 7680, loop_bars: 2 };
    let take: Vec<f32> = (0..96_000).map(|i| if i % 24_000 == 0 { 1.0 } else { 0.0 }).collect(); // a click on every beat of bar 2
    let mut src = take_stream("ben-take-1", &take, 48_000, 1, s_grid, meta(vec!["ben".into()]), 96_000);
    let info = src.info().clone();
    let stamp: StageStreamMeta = serde_json::from_slice(info.meta.as_ref().unwrap()).unwrap();
    assert_eq!(stamp.start_tick, Some(3840), "the take carries its stamp");
    let mut frames: Vec<Frame> = Vec::new();
    while let Some(f) = src.read() {
        frames.push(f);
    }
    assert_eq!(marker_of(&frames[0]), Some(LoopMarker { loop_index: 0, frame: 96_000, loop_frames: 192_000 }));
    assert_eq!(l_grid_check().within(marker_of(&frames[0]).unwrap()), 88_200, "placed by ratio on a 44.1 kHz loop");

    // the listener runs at 44.1 kHz: the same loop is 176 400 frames; it lays the take out by its stamp
    let l_grid = Grid { loop_frames: 176_400, loop_ticks: 7680, loop_bars: 2 };
    let samples: Vec<f32> = frames.iter().flat_map(Frame::f32_samples).collect();
    // resampling is not this test's subject: take every sample at its own position in ticks
    let resampled: Vec<f32> = (0..88_200u64).map(|i| samples[(i * 48_000 / 44_100) as usize]).collect();
    let mut s = Source::new(Mode::Recorded, 1);
    s.set_take(&resampled, l_grid.tick_to_frame(stamp.start_tick.unwrap()), l_grid.loop_frames);
    let mut out = vec![0.0f32; l_grid.loop_frames as usize];
    s.render(&mut out, Some(3 * l_grid.loop_frames), l_grid.loop_frames, l_grid.bar_frames());
    let clicks: Vec<usize> = out.iter().enumerate().filter(|(_, v)| **v > 0.5).map(|(i, _)| i).collect();
    assert_eq!(clicks, vec![88_200, 110_250, 132_300, 154_350], "every click on the listener's own beats of bar 2, exactly");
}

#[test]
fn live_frames_with_markers_land_whole_bars_later_after_network_delay() {
    let grid = Grid { loop_frames: 1600, loop_ticks: 7680, loop_bars: 4 }; // a tiny loop keeps the test fast: 400 frames a bar
    // the sender stamps 40-frame frames with their loop position; the network adds 150 frames of delay and up to 60 of jitter
    let mut wire: Vec<(u64, Frame)> = Vec::new();
    for k in 0..80u64 {
        let abs = k * 40;
        let samples: Vec<f32> = (abs..abs + 40).map(|p| p as f32 + 1.0).collect();
        let mut f = Frame::pcm_f32(k, abs, 1, &samples);
        f.meta = Some(frame_meta(Some(grid.marker(abs))));
        wire.push((abs + 40 + 150 + (k * 37 % 61), f));
    }
    wire.sort_by_key(|w| w.0);
    let mut src = Source::new(Mode::LiveBars(0), 1);
    let bars = drummachine_live::align::bars_for(150.0 * 1000.0 / 48_000.0, 60.0 * 1000.0 / 48_000.0 / 2.0, 32, grid.bar_frames(), 48_000);
    src.set_bars(bars);
    assert_eq!(src.bars(), 1);
    let mut t = 0u64;
    let mut misplaced = 0;
    let mut heard = 0;
    while t < 4000 {
        for (_, f) in wire.iter().filter(|w| w.0 >= t && w.0 < t + 32) {
            src.push(grid.abs(marker_of(f).unwrap()), f.f32_samples());
        }
        let mut out = vec![0.0f32; 32];
        src.render(&mut out, Some(t), grid.loop_frames, grid.bar_frames());
        for (i, v) in out.iter().enumerate() {
            if *v != 0.0 {
                heard += 1;
                if (t + i as u64) != (*v as u64 - 1) + 400 {
                    misplaced += 1;
                }
            }
        }
        t += 32;
    }
    assert_eq!(misplaced, 0, "every sample one bar after its own position");
    assert_eq!(src.late, 0);
    assert!(heard > 3000, "{heard}");
}

#[test]
fn recording_a_collaborator_needs_the_role_and_their_consent() {
    let host = Keypair::generate_ed25519();
    let mut s = Session::host("p", host.clone(), T).unwrap();
    let (ana, ben, viewer) = (Keypair::generate_ed25519(), Keypair::generate_ed25519(), Keypair::generate_ed25519());
    let uid = |k: &Keypair| UserId::of_keypair(k);
    let l = s.share_link(EDITOR, 1000, None, Approval::Auto, T).unwrap();
    s.join(&l, &uid(&ana), T + 1).unwrap();
    let l = s.share_link(ENGINEER, 1000, None, Approval::Auto, T).unwrap();
    s.join(&l, &uid(&ben), T + 1).unwrap();
    let l = s.quick_link(T).unwrap();
    s.join(&l, &uid(&viewer), T + 1).unwrap();
    s.approve(&uid(&viewer), T + 1).unwrap();
    let ana_dry = vec![uid(&ana).to_string()];

    // your own stream is yours
    assert_eq!(may_record(&s, &uid(&ana), &ana_dry, "ana-dry", T + 2), Ok(()));
    // Ben has the role but not Ana's consent yet
    assert_eq!(may_record(&s, &uid(&ben), &ana_dry, "ana-dry", T + 2), Err(Refusal::NeedsConsent { owner: uid(&ana).to_string() }));
    let req = s.consent_request(&uid(&ben), STREAM_RECORD, &uid(&ana), Some("ana-dry"), T + 2).unwrap();
    s.grant(&ana, &req, Duration::Always, T + 3).unwrap();
    assert_eq!(may_record(&s, &uid(&ben), &ana_dry, "ana-dry", T + 4), Ok(()));
    // a mix with the host's audio in it needs the host's consent too (lineage)
    let mix = vec![uid(&ana).to_string(), uid(&host).to_string()];
    assert!(may_record(&s, &uid(&ben), &mix, "ana-dry", T + 4).is_err());
    // a viewer's role does not hold stream.record at all
    assert!(matches!(may_record(&s, &uid(&viewer), &ana_dry, "ana-dry", T + 4), Err(Refusal::Denied { .. })));
    assert!(matches!(may_record(&s, &uid(&ben), &["nonsense".to_string()], "x", T + 4), Err(Refusal::BadLineage(_))));
}
