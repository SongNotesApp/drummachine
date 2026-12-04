//! The loop bank (right of the loop strip and timeline) and the arrangement lane (R2b). The rules live in the session; this draws
//! them and forwards clicks and drags.

use super::{BUTTON_ON, DIM, DrumMachine, LINE, PANEL, PLAYHEAD, STEP_OFF, TEXT, Tip};
use drummachine_desktop::session::{Field, RecState, View};
use gpui::{Context, CursorStyle, Div, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Styled, div, prelude::*, px, relative, rgb};

/// The bank panel's width.
pub(super) const BANK_W: f32 = 240.0;
const CLIP: u32 = 0x6a4fb0;

impl DrumMachine {
    /// The loop bank: Save loop, then each saved loop with its click (load, or record in), + arrangement and ×.
    pub(super) fn bank_panel(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.session;
        let recording = matches!(s.rec_state(), RecState::Recording | RecState::Finishing);
        let mut list = div().id("bank-list").flex().flex_col().gap(px(3.0)).overflow_y_scroll().flex_1().min_h_0();
        for (n, saved) in s.bank().iter().enumerate() {
            let id = saved.id;
            let tip = if recording {
                "Put into the recording from the next bar, mixed with what plays"
            } else {
                "Load onto the loop strip (while recording: put into the recording from the next bar)"
            };
            list = list.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(if s.typed(Field::SavedName { id }).is_some() {
                        // renaming: the name is a typed field (Enter applies, Escape cancels)
                        self.typed_box(("saved-name", n), Field::SavedName { id }, saved.name.clone(), "", false, cx)
                            .flex_1()
                            .overflow_hidden()
                            .into_any_element()
                    } else {
                        self.button(
                            ("saved", n),
                            format!("{} · {} bar{}", saved.name, saved.bars(), if saved.bars() == 1 { "" } else { "s" }),
                            false,
                            BUTTON_ON,
                            cx,
                            move |t, _| {
                                let r = t.session.click_saved(id);
                                t.session.note(r);
                            },
                        )
                        .flex_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .when(recording, |b| b.bg(rgb(0x5a2a2a)))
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
                    self.button("bank-save", "Save loop", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.save_loop("").map(|_| ());
                        t.session.note(r);
                    })
                    .tooltip(|_, cx| cx.new(|_| Tip("Save the loop strip to the bank".into())).into()),
                ),
            )
            .children((!hint.is_empty()).then(|| div().text_xs().text_color(rgb(DIM)).child(hint)))
            .child(list)
    }

    /// The arrangement: saved loops lined up on bars. Drag a clip to move it; click one for its nudge and remove buttons.
    pub(super) fn arrangement(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.session;
        let clips = s.clip_blocks();
        let used = s.arrangement_bars();
        let total = (used + 4).max(8);
        let dragging = self.clip_drag;
        let playhead = (s.view() == View::Arrangement && s.selected_pass().is_none())
            .then(|| s.playhead_beats())
            .flatten()
            .map(|b| (b / (f64::from(total) * 4.0)) as f32);
        let mut lane = div().id("arrangement-lane").relative().h(px(34.0)).w_full().rounded_sm().bg(rgb(STEP_OFF));
        // bar lines
        for b in 0..total {
            lane = lane.child(div().absolute().top_0().bottom_0().left(relative(f32::from(b) / f32::from(total))).w(px(1.0)).bg(rgb(LINE)));
        }
        for c in &clips {
            let index = c.index;
            let at = match dragging {
                Some((i, Some(to))) if i == index => to,
                _ => c.bar,
            };
            let picked = self.clip_sel == Some(index);
            lane = lane.child(
                div()
                    .id(("clip", index))
                    .absolute()
                    .top(px(2.0))
                    .bottom(px(2.0))
                    .left(relative(f32::from(at) / f32::from(total)))
                    .w(relative(f32::from(c.bars) / f32::from(total)))
                    .rounded_sm()
                    .border_2()
                    .border_color(rgb(if picked { PLAYHEAD } else { 0x14161a }))
                    .bg(rgb(CLIP))
                    .opacity(if dragging.is_some_and(|(i, _)| i == index) { 0.7 } else { 0.9 })
                    .overflow_hidden()
                    .px_1()
                    .text_xs()
                    .text_color(rgb(TEXT))
                    .cursor(CursorStyle::OpenHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.menu = None;
                            this.clip_sel = Some(index);
                            this.clip_drag = Some((index, None));
                            cx.notify();
                        }),
                    )
                    .child(c.name.clone()),
            );
        }
        // While a clip is dragged, a slot per bar on top says where it would go.
        if dragging.is_some() {
            for b in 0..total {
                lane = lane.child(
                    div()
                        .id(("slot", usize::from(b)))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(relative(f32::from(b) / f32::from(total)))
                        .w(relative(1.0 / f32::from(total)))
                        .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                            if let Some((i, to)) = this.clip_drag
                                && to != Some(b)
                            {
                                this.clip_drag = Some((i, Some(b)));
                                cx.notify();
                            }
                        })),
                );
            }
        }
        if let Some(f) = playhead {
            lane = lane.child(div().absolute().top_0().bottom_0().left(relative(f.clamp(0.0, 1.0))).w(px(2.0)).bg(rgb(PLAYHEAD)));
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
                    .child(div().text_color(rgb(TEXT)).child(format!("Clip {} · {} · bar {}", index + 1, c.name, c.bar + 1)))
                    .child(
                        self.button("clip-left", "◀", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.nudge_clip(index, -1);
                            t.session.note(r);
                        })
                        .text_xs()
                        .py(px(0.0)),
                    )
                    .child(
                        self.button("clip-right", "▶", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.nudge_clip(index, 1);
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
                        .py(px(0.0)),
                    )
                    .child(self.button("clip-deselect", "Done", false, BUTTON_ON, cx, |t, _| t.clip_sel = None).text_xs().py(px(0.0)))
            }
            None => div().text_xs().text_color(rgb(DIM)).child(if clips.is_empty() {
                "+ on a saved loop lines it up here; Plays › Arrangement plays it".to_string()
            } else {
                format!("{used} bar{} · drag a clip to move it, click it to nudge or remove", if used == 1 { "" } else { "s" })
            }),
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .mx_3()
            .p_2()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(div().flex().flex_row().items_center().gap_2().child(self.lane_tabs(cx)).child(header))
            .child(self.ruler(u32::from(total) * 4))
            .child(lane)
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
        if let Some((index, Some(bar))) = self.clip_drag.take() {
            let r = self.session.move_clip(index, bar);
            self.session.note(r);
        }
        self.clip_drag = None;
    }
}
