//! The loop range bar over the arrangement and song rulers, its Loop toggle and typed ends, the rewind button, and dragging a
//! clip's edge to repeat it.
//!
//! Drag on the loop bar to set a range (whole bars, or steps of the arrangement's Steps per bar when it is finer; hold Alt for beats); drag a band edge to move that end. A click on the band
//! without dragging toggles it. L toggles too, and Home (or ⏮) rewinds to the range's start when it is on, else to bar 1.

use super::{BUTTON_ON, DIM, DrumMachine as DrumApp, Field, LINE, SeekLane, TEXT, Tip, WARN};
use drummachine_desktop::session::position_label;
use gpui::{
    Context, CursorStyle, Div, IntoElement, MouseButton, MouseDownEvent, ParentElement, Stateful, Styled, canvas, div, prelude::*, px, relative, rgb,
    rgba,
};

/// A range being drawn or an end being moved on a loop bar.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct LoopDrag {
    pub lane: SeekLane,
    /// The end that stays put, in ticks.
    pub anchor: u64,
    /// The end under the pointer, in ticks.
    pub moving: u64,
    /// Whether the pointer has moved since the press (a click on the band toggles it).
    pub moved: bool,
}

/// A clip's edge being dragged to repeat it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct RepeatDrag {
    pub index: usize,
    pub forward: bool,
    pub x0: f32,
    /// One repeat's width in pixels.
    pub step_px: f32,
    /// Repeats asked for so far (the drag can come back to fewer).
    pub count: u32,
}

const BAR_H: f32 = 12.0;
/// How near an end a press grabs it, in pixels.
const GRAB: f32 = 6.0;

impl DrumApp {
    /// The left edge, width and beats of a lane's ruler, as last laid out.
    pub(super) fn lane_geometry(&self, lane: SeekLane) -> Option<(f32, f32, f64)> {
        let (origin, width, beats) = match lane {
            SeekLane::Arrangement => {
                let b = self.arrangement_seek_bounds;
                let bar_px = self.arrangement_bar_px();
                if bar_px <= 0.0 {
                    return None;
                }
                let bars = f32::from(b.size.width) / bar_px;
                (b.origin.x, b.size.width, f64::from(bars) * f64::from(drummachine_core::BEATS_PER_BAR))
            }
            SeekLane::Loop => {
                let b = self.loop_seek_bounds;
                (b.origin.x, b.size.width, f64::from(self.session.strip_beats()))
            }
            SeekLane::Song => {
                let b = self.song_seek_bounds;
                let blocks = self.session.timeline_blocks();
                let end = blocks
                    .iter()
                    .map(|bl| bl.start + bl.beats)
                    .fold(self.session.project().loop_.length as f64 / f64::from(drummachine_core::TICKS_PER_BEAT), f64::max);
                (b.origin.x, b.size.width, end.ceil().max(1.0))
            }
        };
        let w = f32::from(width);
        (w > 0.0).then_some((f32::from(origin), w, beats))
    }

    /// The tick under `x` on `lane`'s ruler, rounded to a bar, or to a step of the arrangement's division on the arrangement when it is
    /// finer than whole bars (or to a beat when `fine`, on the other rulers).
    fn loop_beat_at(&self, lane: SeekLane, x: f32, fine: bool) -> Option<u64> {
        let (origin, w, beats) = self.lane_geometry(lane)?;
        let tpb = f64::from(drummachine_core::TICKS_PER_BEAT);
        let at = f64::from(((x - origin) / w).clamp(0.0, 1.0)) * beats * tpb;
        let unit = self.session.loop_range_drag_step(lane == SeekLane::Arrangement, fine) as f64;
        Some(((at / unit).round() * unit).min(beats * tpb) as u64)
    }

    /// The range a loop bar shows: the one being dragged, else the view's.
    fn shown_range(&self, lane: SeekLane) -> Option<(u64, u64, bool)> {
        if let Some(d) = self.loop_drag.filter(|d| d.lane == lane && d.moved) {
            return Some((d.anchor.min(d.moving), d.anchor.max(d.moving), true));
        }
        let r = self.session.loop_range()?;
        (r.end > r.start).then_some((r.start, r.end, r.on))
    }

    /// The strip over a ruler where the loop range is drawn and dragged.
    pub(super) fn loop_bar(&self, lane: SeekLane, beats: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let id = match lane {
            SeekLane::Arrangement => "arrangement-loop-bar",
            SeekLane::Loop => "strip-loop-bar",
            SeekLane::Song => "song-loop-bar",
        };
        let mut bar = div()
            .id(id)
            .relative()
            .w_full()
            .h(px(BAR_H))
            .mb(px(1.0))
            .rounded_sm()
            .bg(rgb(LINE))
            .cursor(CursorStyle::Crosshair)
            .tooltip(|_, cx| {
                cx.new(|_| {
                    Tip("Drag to set a loop range (snaps to Steps per bar; Alt: beats); drag its ends to move them; L turns it on or off".into())
                })
                .into()
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.menu = None;
                    this.session.cancel_typing();
                    let x = f32::from(ev.position.x);
                    let fine = ev.modifiers.alt;
                    let Some(at) = this.loop_beat_at(lane, x, fine) else { return };
                    // an end of the band near the pointer is grabbed; elsewhere a new range starts here
                    let grabbed = this.session.loop_range().filter(|r| r.end > r.start).and_then(|r| {
                        let (origin, w, beats) = this.lane_geometry(lane)?;
                        let px_of = |t: u64| origin + (t as f64 / f64::from(drummachine_core::TICKS_PER_BEAT) / beats) as f32 * w;
                        if (x - px_of(r.end)).abs() <= GRAB {
                            Some((r.start, r.end))
                        } else if (x - px_of(r.start)).abs() <= GRAB {
                            Some((r.end, r.start))
                        } else if x > px_of(r.start) && x < px_of(r.end) {
                            Some((u64::MAX, at)) // inside: a click toggles, a drag draws anew
                        } else {
                            None
                        }
                    });
                    let (anchor, moving) = grabbed.unwrap_or((at, at));
                    this.loop_drag = Some(LoopDrag { lane, anchor, moving, moved: false });
                    cx.notify();
                }),
            );
        if let Some((start, end, on)) = self.shown_range(lane) {
            let ticks = beats.max(1.0) * f64::from(drummachine_core::TICKS_PER_BEAT);
            let (l, w) = ((start as f64 / ticks) as f32, ((end - start) as f64 / ticks) as f32);
            let color = if on { (BUTTON_ON << 8) | 0xd0 } else { (DIM << 8) | 0x60 };
            let edge = |side: bool| {
                let d = div().absolute().top_0().bottom_0().w(px(3.0)).bg(rgb(if on { TEXT } else { DIM })).cursor(CursorStyle::ResizeColumn);
                if side { d.right_0() } else { d.left_0() }
            };
            bar = bar.child(
                div()
                    .id("loop-band")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative(l))
                    .w(relative(w))
                    .rounded_sm()
                    .bg(rgba(color))
                    .child(edge(false))
                    .child(edge(true)),
            );
        }
        bar
    }

    /// Follows the pointer while a loop range is dragged.
    pub(super) fn drag_loop(&mut self, x: f32, fine: bool) {
        let Some(mut d) = self.loop_drag else { return };
        let Some(at) = self.loop_beat_at(d.lane, x, fine) else { return };
        if d.anchor == u64::MAX {
            // pressed inside the band and now dragging: a new range from where it was pressed
            d.anchor = d.moving;
        }
        if at != d.moving || d.moved {
            d.moved = d.moved || at != d.moving;
            d.moving = at;
        }
        self.loop_drag = Some(d);
    }

    /// Ends a loop range drag: the range is set (one Undo), or a click on the band toggles it.
    pub(super) fn finish_loop_drag(&mut self) {
        let Some(d) = self.loop_drag.take() else { return };
        let r = if !d.moved {
            if d.anchor == u64::MAX { self.session.toggle_loop_range() } else { Ok(()) }
        } else if d.anchor == d.moving {
            Ok(())
        } else {
            self.session.set_loop_range_ticks(d.anchor.min(d.moving), d.anchor.max(d.moving))
        };
        self.session.note(r);
    }

    /// The Loop toggle and the range's typed ends, for the arrangement and song headers.
    pub(super) fn loop_controls(&self, cx: &mut Context<Self>) -> Div {
        let range = self.session.loop_range();
        let set = range.filter(|r| r.end > r.start);
        let on = set.is_some_and(|r| r.on);
        let tip = match set {
            Some(r) if r.on => {
                format!("Looping {} to {}: click or L to turn it off (the range stays)", position_label(r.start), position_label(r.end))
            }
            Some(_) => "Loop off: click or L to loop the range again".to_string(),
            None => "Loop four bars from the playhead (L); or drag on the loop bar over the ruler".to_string(),
        };
        let mut row = div().flex().flex_row().items_center().gap_1().text_xs().child(
            self.button("loop-toggle", "Loop", on, BUTTON_ON, cx, |t, _| {
                let r = t.session.toggle_loop_range();
                t.session.note(r);
            })
            .text_xs()
            .py(px(0.0))
            .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone().into())).into()),
        );
        if let Some(r) = set {
            let field = |this: &Self, id: &'static str, which: Field, ticks: u64, cx: &mut Context<Self>| {
                let mut f = this.number_field(id, which, drummachine_desktop::session::position_text(ticks), "", cx).text_xs();
                if this.session.typed(which).is_none() {
                    f = f.border_1().border_color(rgb(super::RULE)).bg(rgb(super::FIELD));
                }
                f
            };
            row = row
                .child(div().text_color(rgb(DIM)).child("bar"))
                .child(field(self, "loop-start", Field::LoopStart, r.start, cx))
                .child(div().text_color(rgb(DIM)).child("to"))
                .child(field(self, "loop-end", Field::LoopEnd, r.end, cx))
                .child(
                    self.button("loop-clear", "\u{d7}", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.clear_loop_range();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Clear the loop range (Undo brings it back)".into())).into()),
                );
        }
        row
    }

    /// ⏮: to the loop range's start when it is on, else to bar 1 (Home).
    pub(super) fn rewind_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let tip = self.session.rewind_label();
        self.button("rewind", "", false, BUTTON_ON, cx, |t, _| t.session.rewind())
            .flex()
            .items_center()
            .child(rewind_icon())
            .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone().into())).into())
    }

    /// Follows the pointer while a clip's edge is dragged: how many whole repeats it asks for.
    pub(super) fn drag_repeat(&mut self, x: f32) {
        if let Some(d) = &mut self.repeat_drag {
            let dx = if d.forward { x - d.x0 } else { d.x0 - x };
            d.count = (dx / d.step_px.max(1.0)).round().max(0.0) as u32;
        }
    }

    /// Ends a clip edge drag: the repeats that fit are added (one Undo).
    pub(super) fn finish_repeat_drag(&mut self) {
        if let Some(d) = self.repeat_drag.take()
            && d.count > 0
        {
            let n = d.count as i32;
            let r = self.session.repeat_clip(d.index, if d.forward { n } else { -n });
            self.session.note(r);
        }
    }

    /// The handles on a clip's ends, and while one is dragged the ghost repeats (and where they stop).
    pub(super) fn clip_edges(&self, index: usize, len: u64, bar_px: f32, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let handle = |forward: bool, cx: &mut Context<Self>| {
            let step_px = len.max(1) as f32 / drummachine_core::model::BAR_TICKS as f32 * bar_px;
            let d = div()
                .id((if forward { "clip-repeat-right" } else { "clip-repeat-left" }, index))
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(6.0))
                .cursor(CursorStyle::ResizeLeftRight)
                .hover(|s| s.bg(rgba(0xffffff40)))
                .tooltip(move |_, cx| {
                    cx.new(|_| {
                        Tip(if forward {
                            "Drag right to repeat this loop into the bars after it"
                        } else {
                            "Drag left to repeat this loop into the bars before it"
                        }
                        .into())
                    })
                    .into()
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.menu = None;
                        this.clip_sel = Some(index);
                        this.repeat_drag = Some(RepeatDrag { index, forward, x0: f32::from(ev.position.x), step_px, count: 0 });
                        cx.notify();
                    }),
                );
            if forward { d.right_0() } else { d.left_0() }
        };
        vec![handle(false, cx).into_any_element(), handle(true, cx).into_any_element()]
    }

    /// Ghost clips for an edge drag in progress, on the lane: the repeats that fit, and a mark where a clip in the way stops them.
    pub(super) fn repeat_ghosts(&self, start: u64, len: u64, bar_px: f32) -> Vec<gpui::AnyElement> {
        let Some(d) = self.repeat_drag else { return Vec::new() };
        let fits = self.session.clip_repeat_room(d.index, d.forward, d.count);
        let bars = len.max(1) as f64 / drummachine_core::model::BAR_TICKS as f64;
        let bar = start as f64 / drummachine_core::model::BAR_TICKS as f64;
        let at = |k: u32| if d.forward { bar + f64::from(k) * bars } else { bar - f64::from(k) * bars };
        let mut out: Vec<gpui::AnyElement> = (1..=fits)
            .map(|k| {
                div()
                    .absolute()
                    .top(px(2.0))
                    .bottom(px(2.0))
                    .left(px(at(k) as f32 * bar_px))
                    .w(px((bars as f32 * bar_px - 2.0).max(4.0)))
                    .rounded_sm()
                    .border_1()
                    .border_color(rgb(TEXT))
                    .bg(rgba((super::CLIP << 8) | 0x60))
                    .into_any_element()
            })
            .collect();
        if fits < d.count {
            // the next one would land on a clip: a warning bar where it stops
            let edge = if d.forward { at(fits + 1) } else { at(fits) };
            out.push(div().absolute().top_0().bottom_0().left(px(edge.max(0.0) as f32 * bar_px - 1.0)).w(px(3.0)).bg(rgb(WARN)).into_any_element());
        }
        out
    }
}

/// The rewind icon, drawn as a vector in the text colour: a bar and a left-pointing triangle (the ⏮ glyph shows as an emoji tile on
/// some systems, so no glyph is used).
fn rewind_icon() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, _, window, _| {
            let (x, y, w, h) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height));
            let at = |dx: f32, dy: f32| gpui::point(px(x + dx * w), px(y + dy * h));
            let color = rgb(TEXT);
            window.paint_quad(gpui::fill(gpui::Bounds::new(at(0.0, 0.0), gpui::size(px(2.0), bounds.size.height)), color));
            let mut tri = gpui::PathBuilder::fill();
            tri.move_to(at(1.0, 0.0));
            tri.line_to(at(1.0, 1.0));
            tri.line_to(at(0.22, 0.5));
            tri.close();
            if let Ok(path) = tri.build() {
                window.paint_path(path, color);
            }
        },
    )
    .w(px(12.0))
    .h(px(11.0))
    .my(px(2.0))
}
