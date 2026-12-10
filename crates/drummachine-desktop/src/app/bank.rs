//! The loop bank (right of the loop strip and timeline) and the arrangement lane (R2b). The rules live in the session; this draws
//! them and forwards clicks and drags.

use super::{BG, BUTTON_ON, CLIP, DIM, DrumMachine, LINE, PANEL, PLAYHEAD, RULE, STEP_OFF, STEP_OFF_ALT, SeekLane, TEXT, Tip};
use drummachine_core::model::BAR_TICKS;
use drummachine_desktop::session::{Field, RecState, View, clip_position_text};
use gpui::{Context, CursorStyle, Div, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Styled, div, prelude::*, px, rgb};
use std::time::Duration;

/// The bank panel's width.
pub(super) const BANK_W: f32 = 240.0;

impl DrumMachine {
    /// The loop bank: Save loop, then each saved loop with its click (load, or record in), + arrangement and ×.
    pub(super) fn bank_panel(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.session;
        let recording = matches!(s.rec_state(), RecState::Recording | RecState::Finishing);
        let mut list = div().id("bank-list-items").flex().flex_col().gap(px(3.0)).w_full();
        let drag = self.bank_drag;
        for (n, saved) in s.bank().iter().enumerate() {
            let id = saved.id;
            if drag.is_some_and(|(_, hover)| hover == Some(n)) {
                list = list.child(div().id(("bank-drop", n)).w_full().h(px(2.0)).bg(rgb(PLAYHEAD)));
            }
            let tip = if recording {
                "Put into the recording from the next bar, mixed with what plays"
            } else {
                "Load onto the loop strip (while recording: put into the recording from the next bar)"
            };
            list = list.child(
                div()
                    .id(("bank-row", n))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .opacity(if drag.is_some_and(|(i, _)| i == id) { 0.5 } else { 1.0 })
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        if let Some((i, hover)) = this.bank_drag
                            && hover != Some(n)
                        {
                            this.bank_drag = Some((i, Some(n)));
                            cx.notify();
                        }
                    }))
                    .child(
                        div()
                            .id(("bank-grip", n))
                            .flex_none()
                            .px_1()
                            .cursor(CursorStyle::OpenHand)
                            .text_xs()
                            .text_color(rgb(DIM))
                            .child("≡")
                            .tooltip(|_, cx| cx.new(|_| Tip("Drag to reorder".into())).into())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.menu = None;
                                    this.bank_drag = Some((id, Some(n)));
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(if s.typed(Field::SavedName { id }).is_some() {
                        self.name_field(("saved-name", n), Field::SavedName { id }, saved.name.clone(), cx).into_any_element()
                    } else {
                        self.button(("saved", n), format!("{} · {}", saved.name, saved.length_label()), false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.click_saved(id);
                            t.session.note(r);
                        })
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .when(recording, |b| b.bg(rgb(songnotes_theme::REC_SURFACE)))
                        .tooltip(move |_, cx| cx.new(|_| Tip(tip.into())).into())
                        .into_any_element()
                    })
                    .child(
                        self.button(("saved-rename", n), "✎", false, BUTTON_ON, cx, move |t, _| t.session.begin_typing(Field::SavedName { id }))
                            .tooltip(|_, cx| cx.new(|_| Tip("Rename (type, then Enter)".into())).into()),
                    )
                    .child(
                        self.button(("saved-arrange", n), "+", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.arrange_saved(id).map(|_| ());
                            t.show_arrangement = true;
                            t.session.note(r);
                        })
                        .tooltip(|_, cx| cx.new(|_| Tip("Add to the end of the arrangement".into())).into()),
                    )
                    .child(
                        self.button(("saved-delete", n), "×", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.delete_saved(id);
                            t.session.note(r);
                        })
                        .tooltip(|_, cx| cx.new(|_| Tip("Remove from the bank (and its clips from the arrangement)".into())).into()),
                    ),
            );
        }
        if drag.is_some() {
            let end = s.bank().len();
            if drag.is_some_and(|(_, hover)| hover == Some(end)) {
                list = list.child(div().id(("bank-drop", end)).w_full().h(px(2.0)).bg(rgb(PLAYHEAD)));
            }
            list = list.child(div().id("bank-drop-end").w_full().h(px(12.0)).on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                if let Some((i, hover)) = this.bank_drag
                    && hover != Some(end)
                {
                    this.bank_drag = Some((i, Some(end)));
                    cx.notify();
                }
            })));
        }
        let hint =
            if s.bank().is_empty() { "Save the loop strip here; then click a saved loop to load it, or to put it into a recording" } else { "" };
        div()
            .flex_none()
            .w(px(BANK_W))
            .flex()
            .flex_col()
            .gap_1()
            .p_2()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(
                div().flex().flex_row().items_center().justify_between().child(div().text_sm().text_color(rgb(TEXT)).child("Loop bank")).child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .child(
                            self.button("bank-save", "Save loop", false, BUTTON_ON, cx, |t, _| {
                                let r = t.session.save_loop("").map(|_| ());
                                t.session.note(r);
                            })
                            .tooltip(|_, cx| cx.new(|_| Tip("Save the loop strip to the bank".into())).into()),
                        )
                        .child(
                            self.button("bank-clear", "Clear", false, BUTTON_ON, cx, |t, _| t.confirm = Some(super::Confirm::ClearBank))
                                .tooltip(|_, cx| cx.new(|_| Tip("Clear the bank and the arrangement (Undo brings them back)".into())).into()),
                        ),
                ),
            )
            .children((!hint.is_empty()).then(|| div().text_xs().text_color(rgb(DIM)).child(hint)))
            .child(div().id("bank-list").flex_1().min_h_0().child(self.scroll_y("bank-scroll", super::scroll::ScrollPane::Bank, cx, list)))
    }

    /// Narrowest a bar may be, so a clip stays readable and grabable (the lane scrolls; it is never fitted to the window).
    pub(super) const ARRANGEMENT_BAR_MIN: f32 = 24.0;
    const ARRANGEMENT_BAR_DEFAULT: f32 = 48.0;

    /// Pixels per arrangement bar at the current zoom (the lane scrolls; it is not squeezed to the window).
    pub(super) fn arrangement_bar_px(&self) -> f32 {
        (Self::ARRANGEMENT_BAR_DEFAULT * self.session.lane_zoom(false))
            .clamp(Self::ARRANGEMENT_BAR_MIN, Self::ARRANGEMENT_BAR_DEFAULT * drummachine_desktop::layout::ARRANGEMENT_ZOOM_RANGE.1)
    }

    /// The arrangement: saved loops lined up on bars. Drag a clip to move it; click one for its nudge and remove buttons.
    /// The lane has no fixed length: it grows and scrolls as clips are placed or dragged past the end.
    pub(super) fn arrangement(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.session;
        let clips = s.clip_blocks();
        let used = s.arrangement_bars();
        let dragging = self.clip_drag;
        let hover = dragging.and_then(|(_, t)| t).map(|t| u32::try_from(t / BAR_TICKS).unwrap_or(u32::MAX).saturating_add(8));
        let total = used.saturating_add(8).max(hover.unwrap_or(0)).max(s.backing_bars().saturating_add(2)).max(16);
        let bar_px = self.arrangement_bar_px();
        let width = total as f32 * bar_px;
        let playhead =
            (s.view() == View::Arrangement && s.selected_pass().is_none()).then(|| s.playhead_beats()).flatten().map(|b| (b as f32 / 4.0) * bar_px);
        let mut lane = div().id("arrangement-lane").relative().h(px(self.session.arrangement_height())).w(px(width)).rounded_sm().bg(rgb(STEP_OFF));
        let division = u32::from(s.arrangement_division());
        // sub-bar grid lines at the chosen division (fainter than the bar lines; left out when the lane is so long they would swamp it)
        if division > 1 && total.saturating_mul(division) <= 4000 {
            for b in 0..total {
                for k in 1..division {
                    let x = (b as f32 + k as f32 / division as f32) * bar_px;
                    let beat = (k * u32::from(drummachine_core::BEATS_PER_BAR)) % division == 0;
                    lane = lane.child(div().absolute().top_0().bottom_0().left(px(x)).w(px(1.0)).bg(rgb(if beat { RULE } else { STEP_OFF_ALT })));
                }
            }
        }
        for b in 0..total {
            lane = lane.child(div().absolute().top_0().bottom_0().left(px(b as f32 * bar_px)).w(px(1.0)).bg(rgb(LINE)));
        }
        for c in &clips {
            let index = c.index;
            let at = match dragging {
                Some((i, Some(to))) if i == index => to,
                _ => c.at,
            };
            let picked = self.clip_sel == Some(index);
            lane = lane.child(
                div()
                    .id(("clip", index))
                    .absolute()
                    .top(px(2.0))
                    .bottom(px(2.0))
                    .left(px(at as f32 / BAR_TICKS as f32 * bar_px))
                    .w(px((c.len as f32 / BAR_TICKS as f32 * bar_px - 2.0).max(4.0)))
                    .rounded_sm()
                    .border_2()
                    .border_color(rgb(if picked { PLAYHEAD } else { BG }))
                    .bg(rgb(CLIP))
                    .opacity(if dragging.is_some_and(|(i, _)| i == index) { 0.7 } else { 0.9 })
                    .overflow_hidden()
                    .px_1()
                    .text_xs()
                    .text_color(rgb(TEXT))
                    .cursor(CursorStyle::OpenHand)
                    .tooltip({
                        let tip = {
                            let len = if c.len.is_multiple_of(BAR_TICKS) {
                                let n = c.len / BAR_TICKS;
                                if n == 1 { "1 bar".to_string() } else { format!("{n} bars") }
                            } else {
                                drummachine_core::model::length_text(c.len)
                            };
                            format!("{}, {}, starts at {}", c.name, len, clip_position_text(c.at))
                        };
                        move |_, cx| cx.new(|_| Tip(tip.clone().into())).into()
                    })
                    .tooltip_show_delay(Duration::from_millis(1500))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.menu = None;
                            this.clip_sel = Some(index);
                            this.clip_drag = Some((index, None));
                            // how far into the clip it was picked up, so a drag keeps that distance (a long clip, or one zoomed in
                            // far, does not jump to put its start under the pointer)
                            let h = this.scroll_handle(super::scroll::ScrollPane::Arrangement).clone();
                            let content_x = f32::from(ev.position.x) - f32::from(h.bounds().origin.x) - f32::from(h.offset().x);
                            let picked = (f64::from(content_x) / f64::from(this.arrangement_bar_px()) * BAR_TICKS as f64).max(0.0) as u64;
                            let start = this.session.project().arrangement.clips.get(index).map_or(0, |c| c.at);
                            this.clip_grab = Some(picked.saturating_sub(start));
                            cx.notify();
                        }),
                    )
                    .child(c.name.clone())
                    .children(self.clip_edges(index, c.len, bar_px, cx)),
            );
            if self.repeat_drag.is_some_and(|d| d.index == index) {
                lane = lane.children(self.repeat_ghosts(c.at, c.len, bar_px));
            }
        }
        // While a clip is dragged, a slot per step of the division on top says where it would go; dragging past the end grows the lane.
        if dragging.is_some() {
            let per = if total.saturating_mul(division) <= 4000 { division } else { 1 };
            let step = BAR_TICKS / u64::from(per);
            for n in 0..total * per {
                let at = u64::from(n) * step;
                lane = lane.child(
                    div()
                        .id(("slot", n as usize))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(n as f32 * bar_px / per as f32))
                        .w(px(bar_px / per as f32))
                        .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                            if let Some((i, to)) = this.clip_drag {
                                // the clip keeps the distance between its start and where it was picked up
                                let at = this.session.snap_arrangement(at.saturating_sub(this.clip_grab.unwrap_or(0)));
                                if to != Some(at) {
                                    this.clip_drag = Some((i, Some(at)));
                                    cx.notify();
                                }
                            }
                        })),
                );
            }
        }
        if let Some(x) = playhead {
            lane = lane.child(self.playhead_at_px(x, SeekLane::Arrangement, cx));
        }
        let header = match self.clip_sel.and_then(|i| clips.iter().find(|c| c.index == i)) {
            Some(c) => {
                let index = c.index;
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(rgb(TEXT)).child(format!("Clip {} · {} · {}", index + 1, c.name, clip_position_text(c.at))))
                    .child(
                        self.button("clip-left", "◀", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.nudge_clip_steps(index, -1);
                            t.session.note(r);
                        })
                        .text_xs()
                        .py(px(0.0)),
                    )
                    .child(
                        self.button("clip-right", "▶", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.nudge_clip_steps(index, 1);
                            t.session.note(r);
                        })
                        .text_xs()
                        .py(px(0.0)),
                    )
                    .child(
                        self.button("clip-remove", "Remove", false, BUTTON_ON, cx, move |t, _| {
                            t.clip_sel = None;
                            let r = t.session.remove_clip(index);
                            t.session.note(r);
                        })
                        .text_xs()
                        .py(px(0.0))
                        .tooltip(|_, cx| cx.new(|_| Tip("Remove (Delete or Backspace; Undo brings it back)".into())).into()),
                    )
                    .child(self.button("clip-deselect", "Done", false, BUTTON_ON, cx, |t, _| t.clip_sel = None).text_xs().py(px(0.0)))
            }
            None => div().text_xs().text_color(rgb(DIM)).child(if clips.is_empty() {
                "+ on a saved loop lines it up here; Plays › Arrangement plays it".to_string()
            } else {
                format!("{} · drag a clip to move it, click it to nudge or remove", s.arrangement_length_text())
            }),
        };
        let zoom = self.zoom_buttons(false, cx);
        let lane_body = div()
            .flex()
            .flex_col()
            .w(px(width))
            .child(self.loop_bar(SeekLane::Arrangement, f64::from(total * u32::from(drummachine_core::BEATS_PER_BAR)), cx))
            .child(self.seekable_ruler(SeekLane::Arrangement, self.arrangement_ruler(total, bar_px), cx))
            .children(self.backing_wave(width, bar_px, cx))
            .child(lane);
        let scroll = self.zoom_wheel(false, self.scroll_x("arrangement-scroll", super::scroll::ScrollPane::Arrangement, cx, lane_body), cx);
        let clear = self
            .button("arrangement-clear", "Clear", false, BUTTON_ON, cx, |t, _| t.confirm = Some(super::Confirm::ClearArrangement))
            .text_xs()
            .py(px(0.0))
            .tooltip(|_, cx| cx.new(|_| Tip("Clear every clip from the arrangement (Undo brings them back)".into())).into());
        let load =
            self.button("backing-add", "Backing track\u{2026}", false, BUTTON_ON, cx, |t, cx| t.load_backing(cx)).text_xs().py(px(0.0)).tooltip(
                |_, cx| {
                    cx.new(|_| Tip("Load a WAV to play under the arrangement while you lay loops out; its tempo is looked for too".into())).into()
                },
            );
        div()
            .flex_none()
            .flex()
            .flex_col()
            .mx_3()
            .p_2()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(self.lane_tabs(cx))
                    .child(header)
                    .child(zoom)
                    .child(clear)
                    .child(self.loop_controls(cx))
                    .children(self.session.backing().is_none().then_some(load)),
            )
            .child(self.arrangement_division_row(cx))
            .children(self.backing_controls(cx))
            .child(scroll)
            .child(self.arrangement_handle(cx))
    }

    /// Steps per bar for placing clips, the loop strip's control: Bar (whole bars, the default) and the same divisions the strip
    /// offers. Clip drags, edge repeats and nudges snap to it; it is saved with the project.
    fn arrangement_division_row(&self, cx: &mut Context<Self>) -> Div {
        let now = self.session.arrangement_division();
        let mut row =
            div().flex().flex_row().flex_wrap().items_center().gap_1().mt_1().child(div().text_xs().text_color(rgb(DIM)).child("Steps per bar"));
        let mut options: Vec<(String, u16)> = vec![("Bar · 1".to_string(), 1)];
        options.extend(drummachine_core::Grid::ALL.into_iter().map(|g| {
            (
                format!("{} · {}", g.name(), u32::from(g.steps_per_beat()) * u32::from(drummachine_core::BEATS_PER_BAR)),
                (u32::from(g.steps_per_beat()) * u32::from(drummachine_core::BEATS_PER_BAR)) as u16,
            )
        }));
        for (i, (label, steps)) in options.into_iter().enumerate() {
            row = row.child(
                self.button(("arrangement-division", i), label, now == steps, BUTTON_ON, cx, move |t, _| {
                    let r = t.session.set_arrangement_division(steps);
                    t.session.note(r);
                })
                .text_xs()
                .py(px(0.0)),
            );
        }
        row
    }

    /// Zooms a lane (the arrangement, or the timeline when `timeline`) by `factor`, saved for the project, and scrolls so the place at
    /// window x `anchor_x` stays where it is: the pointer for the wheel, the middle of the view (`None`) for the buttons.
    /// `scrolled_by_wheel` is how far the wheel event that asks for this zoom has already scrolled the lane sideways (0 for buttons).
    pub(super) fn zoom_lane(&mut self, timeline: bool, factor: f32, anchor_x: Option<f32>, scrolled_by_wheel: f32) {
        let pane = if timeline { super::scroll::ScrollPane::Timeline } else { super::scroll::ScrollPane::Arrangement };
        let before = self.session.lane_zoom(timeline);
        self.session.set_lane_zoom(timeline, before * factor);
        let after = self.session.lane_zoom(timeline);
        let h = self.scroll_handle(pane).clone();
        let bounds = h.bounds();
        let mut off = h.offset();
        // the lane's own scroll view has already taken this wheel event as a sideways scroll (it runs first); take that back
        let before_x = f32::from(off.x) - scrolled_by_wheel;
        if (after - before).abs() < 1e-6 {
            // at the end of the zoom range: nothing zooms, and Ctrl+wheel does not scroll either
            off.x = px(before_x);
            h.set_offset(off);
            return;
        }
        let x = anchor_x.map_or(f32::from(bounds.size.width) / 2.0, |x| x - f32::from(bounds.origin.x));
        let content_x = x - before_x;
        off.x = px((x - content_x * after / before).min(0.0));
        h.set_offset(off);
    }

    /// How much one press of a zoom button changes a lane: the arrangement goes in steps of half again (it has a wide range, down
    /// to 1/64 of a bar), the timeline by a quarter.
    fn zoom_button_factor(timeline: bool) -> f32 {
        if timeline { 1.25 } else { 1.5 }
    }

    /// − and + zoom a lane out and in around the middle of the view (the arrangement, or the timeline when `timeline`); saved for the project.
    pub(super) fn zoom_buttons(&self, timeline: bool, cx: &mut Context<Self>) -> Div {
        let f = Self::zoom_button_factor(timeline);
        let (out, inn) = if timeline { ("timeline-zoom-out", "timeline-zoom-in") } else { ("arrangement-zoom-out", "arrangement-zoom-in") };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                self.button(out, "\u{2212}", false, BUTTON_ON, cx, move |t, _| t.zoom_lane(timeline, 1.0 / f, None, 0.0))
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            Tip("Zoom out around the middle of the view (Ctrl+wheel over the lane zooms at the pointer; saved with this project)"
                                .into())
                        })
                        .into()
                    }),
            )
            .child(self.button(inn, "+", false, BUTTON_ON, cx, move |t, _| t.zoom_lane(timeline, f, None, 0.0)).text_xs().py(px(0.0)).tooltip(
                |_, cx| {
                    cx.new(|_| {
                        Tip("Zoom in around the middle of the view (Ctrl+wheel over the lane zooms at the pointer; saved with this project)".into())
                    })
                    .into()
                },
            ))
    }

    /// Ctrl (or Cmd) with the wheel over a lane zooms it, keeping the place under the pointer put; a plain wheel still scrolls.
    pub(super) fn zoom_wheel(&self, timeline: bool, child: Div, cx: &mut Context<Self>) -> Div {
        child.on_scroll(cx.listener(move |this, ev: &gpui::ScrollEvent, window, cx| {
            if !(ev.modifiers.control || ev.modifiers.platform) {
                return;
            }
            cx.stop_propagation();
            let d = f32::from(ev.delta.pixel_delta(window.line_height()).y);
            if d == 0.0 {
                return;
            }
            // the arrangement's pane scrolls sideways only, so its scroll view has taken the wheel as a sideways scroll already
            let taken = if timeline { 0.0 } else { d };
            this.zoom_lane(timeline, 1.0 + (d / 400.0).clamp(-0.5, 0.5), Some(f32::from(ev.position.x)), taken);
            cx.notify();
        }))
    }

    fn arrangement_ruler(&self, bars: u32, bar_px: f32) -> impl IntoElement {
        let step: u32 = if bars > 1024 {
            16
        } else if bars > 256 {
            8
        } else if bars > 64 {
            4
        } else {
            1
        };
        let mut row = div().id("arrangement-ruler").flex().flex_row().h(px(16.0)).w(px(bars as f32 * bar_px));
        for b in 0..bars {
            let label = if b % step == 0 { format!("{}", b + 1) } else { String::new() };
            row = row.child(
                div()
                    .w(px(bar_px))
                    .flex_none()
                    .h_full()
                    .border_l_1()
                    .border_color(rgb(LINE))
                    .pl(px(2.0))
                    .text_xs()
                    .text_color(rgb(DIM))
                    .overflow_hidden()
                    .child(label),
            );
        }
        row
    }

    /// Timeline | Arrangement: which lane the panel under the loop strip shows.
    pub(super) fn lane_tabs(&self, cx: &mut Context<Self>) -> Div {
        let on = self.show_arrangement;
        div()
            .flex()
            .flex_row()
            .gap_1()
            .child(self.button("lane-timeline", "Timeline", !on, BUTTON_ON, cx, |t, _| t.show_arrangement = false).text_xs().py(px(0.0)))
            .child(
                self.button(
                    "lane-arrangement",
                    format!("Arrangement · {}", self.session.project().arrangement.clips.len()),
                    on,
                    BUTTON_ON,
                    cx,
                    |t, _| t.show_arrangement = true,
                )
                .text_xs()
                .py(px(0.0)),
            )
    }

    /// Ends a clip drag: the clip moves where it was dropped (one change for undo).
    pub(super) fn finish_clip_drag(&mut self) {
        if let Some((index, Some(at))) = self.clip_drag.take() {
            let r = self.session.move_clip_to(index, at);
            self.session.note(r);
        }
        self.clip_drag = None;
    }

    /// Ends a bank-row drag: the saved loop moves to the drop index (one change for undo).
    pub(super) fn finish_bank_drag(&mut self) {
        if let Some((id, Some(to))) = self.bank_drag.take() {
            let from = self.session.bank().iter().position(|s| s.id == id);
            if let Some(from) = from {
                let dest = if to > from { to.saturating_sub(1) } else { to };
                let dest = dest.min(self.session.bank().len().saturating_sub(1));
                if dest != from {
                    let r = self.session.move_saved(id, dest);
                    self.session.note(r);
                }
            }
        }
        self.bank_drag = None;
    }
}
