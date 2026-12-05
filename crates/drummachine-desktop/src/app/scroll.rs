//! A visible, themed, draggable scrollbar for a GPUI scroll view. It is painted over the edge of the
//! view (it does not change layout) and is omitted when the content already fits.

use super::{DrumMachine, LINE, RULE};
use gpui::{
    Context, CursorStyle, Div, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, ScrollEvent, ScrollHandle, Stateful,
    Styled, div, prelude::*, px, rgb,
};
use songnotes_theme as theme;

/// Thickness of the overlay track.
const BAR: f32 = 10.0;
/// Smallest thumb, so a long canvas is still grabable.
const THUMB_MIN: f32 = 24.0;

/// Which tracked pane a drag belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ScrollPane {
    Arrangement,
    LoopRows,
    Bank,
    Pads,
    Timeline,
}

/// A drag of a scrollbar thumb (or a click on its track that starts one).
pub(super) struct ScrollDrag {
    pub pane: ScrollPane,
    pub vertical: bool,
    start_pointer: f32,
    start_scroll: f32,
    track: f32,
    thumb: f32,
    max: f32,
}

impl DrumMachine {
    pub(super) fn scroll_handle(&self, pane: ScrollPane) -> &ScrollHandle {
        match pane {
            ScrollPane::Arrangement => &self.arrangement_scroll,
            ScrollPane::LoopRows => &self.loop_rows_scroll,
            ScrollPane::Bank => &self.bank_scroll,
            ScrollPane::Pads => &self.pads_scroll,
            ScrollPane::Timeline => &self.timeline_scroll,
        }
    }

    /// A bit for each pane that currently overflows, used to show or hide the bar after layout.
    pub(super) fn overflow_sig(&self) -> u8 {
        let bit = |p: ScrollPane, vertical: bool, i: u8| -> u8 {
            let h = self.scroll_handle(p);
            let max = if vertical { f32::from(h.max_offset().y) } else { f32::from(h.max_offset().x) };
            if max > 0.5 { 1 << i } else { 0 }
        };
        bit(ScrollPane::Arrangement, false, 0)
            | bit(ScrollPane::LoopRows, true, 1)
            | bit(ScrollPane::Bank, true, 2)
            | bit(ScrollPane::Pads, false, 3)
            | bit(ScrollPane::LoopRows, false, 5)
            | bit(ScrollPane::Pads, true, 6)
            | bit(ScrollPane::Timeline, false, 7)
    }

    /// Horizontal scroll view with an overlay scrollbar when the child is wider than the pane.
    pub(super) fn scroll_x(&self, id: &'static str, pane: ScrollPane, cx: &mut Context<Self>, child: impl IntoElement) -> Div {
        self.scroll_pane(id, pane, false, cx, child)
    }

    /// Vertical scroll view with an overlay scrollbar when the child is taller than the pane.
    pub(super) fn scroll_y(&self, id: &'static str, pane: ScrollPane, cx: &mut Context<Self>, child: impl IntoElement) -> Div {
        self.scroll_pane(id, pane, true, cx, child)
    }

    /// A view that scrolls both ways, with an overlay scrollbar on each axis that overflows. It fills a height-bounded parent.
    /// Shift+wheel (or a sideways trackpad swipe) scrolls sideways; a plain wheel scrolls sideways too when only that axis overflows.
    pub(super) fn scroll_xy(&self, id: &'static str, pane: ScrollPane, cx: &mut Context<Self>, child: impl IntoElement) -> Div {
        let handle = self.scroll_handle(pane).clone();
        let view = div().id(id).size_full().overflow_scroll().track_scroll(&handle).child(child);
        let mut pane_el = div()
            .relative()
            .size_full()
            .on_scroll(cx.listener(move |this, ev: &ScrollEvent, window, cx| {
                let h = this.scroll_handle(pane);
                let max = h.max_offset();
                let d = ev.delta.pixel_delta(window.line_height());
                if f32::from(max.y) > 0.5 || f32::from(max.x) <= 0.5 || f32::from(d.x) != 0.0 {
                    return;
                }
                let mut off = h.offset();
                let x = (f32::from(off.x) + f32::from(d.y)).clamp(-f32::from(max.x), 0.0);
                if x != f32::from(off.x) {
                    off.x = px(x);
                    h.set_offset(off);
                    cx.notify();
                }
            }))
            .child(view);
        for vertical in [false, true] {
            if let Some(bar) = self.scroll_bar(id, pane, vertical, cx) {
                pane_el = pane_el.child(bar);
            }
        }
        pane_el
    }

    fn scroll_pane(&self, id: &'static str, pane: ScrollPane, vertical: bool, cx: &mut Context<Self>, child: impl IntoElement) -> Div {
        let handle = self.scroll_handle(pane).clone();
        // A horizontal pane takes its height from the child (pad columns, arrangement lane).
        // A vertical pane fills a height-bounded parent (loop rows, bank, the lower window).
        let view = if vertical { div().id(id).size_full().overflow_y_scroll() } else { div().id(id).w_full().overflow_x_scroll() }
            .track_scroll(&handle)
            .child(child);
        let mut pane_el = if vertical { div().relative().size_full() } else { div().relative().w_full() }.child(view);
        if let Some(bar) = self.scroll_bar(id, pane, vertical, cx) {
            pane_el = pane_el.child(bar);
        }
        pane_el
    }

    fn scroll_bar(&self, id: &'static str, pane: ScrollPane, vertical: bool, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let handle = self.scroll_handle(pane);
        let max = if vertical { f32::from(handle.max_offset().y) } else { f32::from(handle.max_offset().x) };
        let view = if vertical { f32::from(handle.bounds().size.height) } else { f32::from(handle.bounds().size.width) };
        if max <= 0.5 || view <= 1.0 {
            return None;
        }
        let content = view + max;
        let thumb = (view / content * view).clamp(THUMB_MIN, view);
        let range = (view - thumb).max(1.0);
        let scroll = if vertical { -f32::from(handle.offset().y) } else { -f32::from(handle.offset().x) };
        let t = (scroll / max * range).clamp(0.0, range);
        let track = if vertical {
            div().id(format!("{id}-y-track")).absolute().top_0().bottom_0().right_0().w(px(BAR))
        } else {
            div().id(format!("{id}-x-track")).absolute().left_0().right_0().bottom_0().h(px(BAR))
        };
        let thumb_el = if vertical {
            div().id(format!("{id}-y-thumb")).absolute().top(px(t)).right_0().w(px(BAR)).h(px(thumb))
        } else {
            div().id(format!("{id}-x-thumb")).absolute().left(px(t)).bottom_0().h(px(BAR)).w(px(thumb))
        };
        Some(
            track
                .bg(rgb(LINE))
                .cursor(if vertical { CursorStyle::ResizeUpDown } else { CursorStyle::ResizeLeftRight })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.begin_scroll_drag(pane, vertical, ev.position, true);
                        cx.notify();
                    }),
                )
                .child(thumb_el.rounded_sm().bg(rgb(RULE)).hover(|s| s.bg(rgb(theme::JADE))).cursor(CursorStyle::PointingHand).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.begin_scroll_drag(pane, vertical, ev.position, true);
                        cx.notify();
                    }),
                )),
        )
    }

    /// Starts a thumb drag, or jumps to a track click first when `jump_to_pointer`.
    pub(super) fn begin_scroll_drag(&mut self, pane: ScrollPane, vertical: bool, position: Point<Pixels>, jump_to_pointer: bool) {
        let handle = self.scroll_handle(pane);
        let max = if vertical { f32::from(handle.max_offset().y) } else { f32::from(handle.max_offset().x) };
        let view = if vertical { f32::from(handle.bounds().size.height) } else { f32::from(handle.bounds().size.width) };
        if max <= 0.5 || view <= 1.0 {
            return;
        }
        let thumb = (view / (view + max) * view).clamp(THUMB_MIN, view);
        let range = (view - thumb).max(1.0);
        let origin = if vertical { f32::from(handle.bounds().origin.y) } else { f32::from(handle.bounds().origin.x) };
        let pointer = (if vertical { f32::from(position.y) } else { f32::from(position.x) }) - origin;
        let mut scroll = if vertical { -f32::from(handle.offset().y) } else { -f32::from(handle.offset().x) };
        if jump_to_pointer {
            // Place the thumb so its centre meets the pointer (clamped).
            let t = (pointer - thumb / 2.0).clamp(0.0, range);
            scroll = t / range * max;
            let mut off = handle.offset();
            if vertical {
                off.y = px(-scroll);
            } else {
                off.x = px(-scroll);
            }
            handle.set_offset(off);
        }
        self.scroll_drag = Some(ScrollDrag { pane, vertical, start_pointer: pointer, start_scroll: scroll, track: view, thumb, max });
    }

    pub(super) fn drag_scroll(&mut self, ev: &MouseMoveEvent) -> bool {
        let Some(drag) = &self.scroll_drag else { return false };
        if ev.pressed_button != Some(MouseButton::Left) {
            self.scroll_drag = None;
            return true;
        }
        let handle = self.scroll_handle(drag.pane);
        let origin = if drag.vertical { f32::from(handle.bounds().origin.y) } else { f32::from(handle.bounds().origin.x) };
        let pointer = (if drag.vertical { f32::from(ev.position.y) } else { f32::from(ev.position.x) }) - origin;
        let range = (drag.track - drag.thumb).max(1.0);
        let scroll = (drag.start_scroll + (pointer - drag.start_pointer) / range * drag.max).clamp(0.0, drag.max);
        let mut off = handle.offset();
        if drag.vertical {
            off.y = px(-scroll);
        } else {
            off.x = px(-scroll);
        }
        handle.set_offset(off);
        true
    }

    /// Keeps the arrangement playhead in view while it is rolling, without fighting a live seek or scrollbar drag.
    pub(super) fn follow_arrangement_playhead(&self) {
        if self.playhead_drag.is_some() || self.scroll_drag.is_some() {
            return;
        }
        if !self.show_arrangement || !self.session.is_playing() {
            return;
        }
        let Some(beats) = self.session.playhead_beats() else { return };
        let x = (beats as f32 / 4.0) * self.arrangement_bar_px();
        let handle = &self.arrangement_scroll;
        let view = f32::from(handle.bounds().size.width);
        if view <= 1.0 {
            return;
        }
        let left = -f32::from(handle.offset().x);
        let right = left + view;
        let margin = (view * 0.12).clamp(16.0, 64.0);
        if x >= left + margin && x <= right - margin {
            return;
        }
        let max = f32::from(handle.max_offset().x);
        let target = if x > right - margin { (x - view * 0.65).clamp(0.0, max) } else { (x - view * 0.2).clamp(0.0, max) };
        let mut off = handle.offset();
        off.x = px(-target);
        handle.set_offset(off);
    }
}
