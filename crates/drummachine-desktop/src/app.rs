//! The GPUI view: a chromeless window with a title bar, a transport row and the pad grid. It forwards events to the [`Session`] and
//! draws what the session says; the rules it follows are in the library and tested there.

use drummachine_core::hotkeys::Modifiers;
use drummachine_desktop::audio::Audio;
use drummachine_desktop::layout::{cell, grid};
use drummachine_desktop::session::Session;
use drummachine_desktop::window::{Edge, controls_for};
use gpui::{
    App, Context, CursorStyle, Decorations, FocusHandle, Focusable, IntoElement, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, ResizeEdge, SharedString, Styled, Window, div, prelude::*, px, rgb,
};
use std::time::Duration;

const BAR: f32 = 32.0;
const EDGE: f32 = 6.0;
const CORNER: f32 = 12.0;

const BG: u32 = 0x16181d;
const BAR_BG: u32 = 0x20232a;
const PAD: u32 = 0x2b303b;
const PAD_LIT: u32 = 0xe0a030;
const PAD_GATE: u32 = 0x2f3a4a;
const TEXT: u32 = 0xffffff;
const DIM: u32 = 0x9aa3b2;

pub struct DrumMachine {
    session: Session,
    // Held for its Drop: the sound stops when the window state goes.
    _audio: Audio,
    focus: FocusHandle,
    tiling: bool,
    status: SharedString,
    latency_log: bool,
    bar_pressed: bool,
}

impl DrumMachine {
    pub fn new(session: Session, audio: Audio, status: String, tiling: bool, latency_log: bool, cx: &mut Context<Self>) -> Self {
        DrumMachine { session, _audio: audio, focus: cx.focus_handle(), tiling, status: status.into(), latency_log, bar_pressed: false }
    }

    /// Starts the poll of what the audio thread reported, and the blur handlers. Call once after the window exists.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Losing focus or the window going inactive releases every held pad, so none sticks.
        cx.on_blur(&self.focus.clone(), window, |this, _, cx| {
            this.session.focus_lost();
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.session.focus_lost();
                cx.notify();
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(4)).await;
                let alive = this
                    .update(cx, |this, cx| {
                        if this.session.poll() {
                            cx.notify();
                        }
                        if this.latency_log {
                            for ms in this.session.take_latency_ms() {
                                println!("press-to-block ms={ms:.3}");
                            }
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn mods(m: &gpui::Modifiers) -> Modifiers {
        Modifiers { control: m.control, shift: m.shift, alt: m.alt, platform: m.platform }
    }

    fn control(&self, label: &'static str, cx: &mut Context<Self>, act: fn(&mut Window, &mut App)) -> impl IntoElement {
        div()
            .id(label)
            .w(px(40.0))
            .h(px(BAR))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT))
            .hover(|s| s.bg(rgb(0x3a3f4b)))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    act(window, cx);
                }),
            )
            .child(label)
    }

    fn button(&self, label: &'static str, cx: &mut Context<Self>, act: fn(&mut Session)) -> impl IntoElement {
        div()
            .id(label)
            .px_3()
            .py_1()
            .rounded_md()
            .bg(rgb(PAD))
            .text_color(rgb(TEXT))
            .hover(|s| s.bg(rgb(0x3a3f4b)))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    act(&mut this.session);
                    cx.notify();
                }),
            )
            .child(label)
    }

    fn edge(&self, e: Edge, cx: &mut Context<Self>) -> impl IntoElement {
        let (cursor, base, resize) = match e {
            Edge::Top => (CursorStyle::ResizeUpDown, div().w_full().h(px(EDGE)).top_0().left_0(), ResizeEdge::Top),
            Edge::Bottom => (CursorStyle::ResizeUpDown, div().w_full().h(px(EDGE)).bottom_0().left_0(), ResizeEdge::Bottom),
            Edge::Left => (CursorStyle::ResizeLeftRight, div().h_full().w(px(EDGE)).left_0().top_0(), ResizeEdge::Left),
            Edge::Right => (CursorStyle::ResizeLeftRight, div().h_full().w(px(EDGE)).right_0().top_0(), ResizeEdge::Right),
            Edge::TopLeft => (CursorStyle::ResizeUpLeftDownRight, div().w(px(CORNER)).h(px(CORNER)).top_0().left_0(), ResizeEdge::TopLeft),
            Edge::TopRight => (CursorStyle::ResizeUpRightDownLeft, div().w(px(CORNER)).h(px(CORNER)).top_0().right_0(), ResizeEdge::TopRight),
            Edge::BottomLeft => (CursorStyle::ResizeUpRightDownLeft, div().w(px(CORNER)).h(px(CORNER)).bottom_0().left_0(), ResizeEdge::BottomLeft),
            Edge::BottomRight => {
                (CursorStyle::ResizeUpLeftDownRight, div().w(px(CORNER)).h(px(CORNER)).bottom_0().right_0(), ResizeEdge::BottomRight)
            }
        };
        base.absolute().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |_, _: &MouseDownEvent, window, _| {
                window.start_window_resize(resize);
            }),
        )
    }
}

impl Focusable for DrumMachine {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DrumMachine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = controls_for(self.tiling);
        let mut bar = div()
            .id("bar")
            .w_full()
            .h(px(BAR))
            .flex()
            .flex_row()
            .items_center()
            .bg(rgb(BAR_BG))
            // The window move starts on the first drag motion (see the root's mouse-move), not on the press: on X11 the move grabs the
            // pointer and the second click of a double click would never arrive.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, _| {
                    if ev.click_count == 2 {
                        this.bar_pressed = false;
                        window.zoom_window();
                    } else {
                        this.bar_pressed = true;
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.bar_pressed = false))
            .child(div().flex_1().pl(px(12.0)).text_color(rgb(DIM)).child("SongNotes drum machine"));
        if controls.minimize {
            bar = bar.child(self.control("–", cx, |w, _| w.minimize_window()));
        }
        if controls.maximize {
            bar = bar.child(self.control("□", cx, |w, _| w.zoom_window()));
        }
        if controls.close {
            bar = bar.child(self.control("×", cx, |_, cx| cx.quit()));
        }

        let play_label = if self.session.is_playing() { "Pause" } else { "Play" };
        let transport = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .child(self.button(play_label, cx, |s| s.toggle_play()))
            .child(self.button("Stop", cx, |s| s.stop()))
            .child(div().text_color(rgb(DIM)).child(format!("{:.0} BPM", self.session.bpm())));

        let n = self.session.pad_count();
        let (cols, rows) = grid(n);
        let mut grid_rows: Vec<Vec<Option<usize>>> = vec![vec![None; cols]; rows];
        for i in 0..n {
            let (r, c) = cell(i, cols, rows);
            grid_rows[r][c] = Some(i);
        }
        let mut pads = div().flex_1().flex().flex_col().gap_2().p_4();
        for row in grid_rows {
            let mut line = div().flex_1().flex().flex_row().gap_2();
            for slot in row {
                let Some(i) = slot else {
                    line = line.child(div().flex_1());
                    continue;
                };
                let lit = self.session.is_lit(i);
                let base = if self.session.pad_is_gate(i) { PAD_GATE } else { PAD };
                line = line.child(
                    div()
                        .id(("pad", i))
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .rounded_md()
                        .bg(rgb(if lit { PAD_LIT } else { base }))
                        .text_color(rgb(if lit { 0x16181d } else { TEXT }))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                this.session.mouse_down(i);
                                cx.notify();
                            }),
                        )
                        .child(div().child(self.session.pad_label(i).to_string()))
                        .child(div().text_sm().opacity(0.6).child(self.session.pad_key(i).unwrap_or("").to_uppercase())),
                );
            }
            pads = pads.child(line);
        }

        let mut root = div()
            .id("root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                this.session.key_down(&k.key, Self::mods(&k.modifiers), ev.is_held);
                cx.notify();
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| {
                let k = &ev.keystroke;
                this.session.key_up(&k.key, Self::mods(&k.modifiers));
                cx.notify();
            }))
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _, cx| {
                this.session.modifiers_changed(Self::mods(&ev.modifiers));
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.session.mouse_up();
                    cx.notify();
                }),
            )
            // On the root, not the bar: a fast drag leaves the bar before the first motion event arrives.
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, _| {
                if this.bar_pressed && ev.pressed_button == Some(MouseButton::Left) {
                    this.bar_pressed = false;
                    window.start_window_move();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .child(bar)
            .child(transport)
            .child(pads)
            .child(div().px_4().pb_2().text_sm().text_color(rgb(DIM)).child(self.status.clone()));
        if !window.is_maximized() && matches!(window.window_decorations(), Decorations::Client { .. }) {
            for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right, Edge::TopLeft, Edge::TopRight, Edge::BottomLeft, Edge::BottomRight] {
                root = root.child(self.edge(e, cx));
            }
        }
        root
    }
}
