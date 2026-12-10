//! The backing track on the arrangement panel: its controls (volume, mute, start nudge, whether exports include it) and its
//! waveform, laid on the same bars as the clips so the downbeat can be lined up by eye and by ear. The rules live in the session;
//! this draws them and forwards clicks.

use super::{BG, BUTTON_ON, DIM, DrumMachine, PANEL, PLAYHEAD, SeekLane, TEXT, Tip, theme};
use drummachine_desktop::session::{BackingInfo, Field, number_text};
use gpui::{
    Bounds, Context, CursorStyle, Div, Hsla, MouseButton, MouseDownEvent, ParentElement, Stateful, Styled, canvas, div, fill, point, prelude::*, px,
    rgb, size,
};
use std::rc::Rc;

/// Height of the waveform row.
const WAVE_H: f32 = 44.0;
/// How far one nudge click moves the track's start, in milliseconds.
const NUDGE_MS: f64 = 10.0;

impl DrumMachine {
    /// Picks a WAV and makes it the backing track (it also looks for the tempo, with the usual notice).
    pub(super) fn load_backing(&mut self, cx: &mut Context<Self>) {
        self.pick_paths(true, "Load a WAV backing track", cx, |this, path, _| {
            let r = this.session.load_backing_file(&path);
            if r.is_ok() {
                this.show_arrangement = true;
            }
            this.session.note(r);
        });
    }

    /// The "load" button when there is no track, and the track's controls when there is one.
    pub(super) fn backing_controls(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let b = self.session.backing()?;
        let gain_field = |this: &Self, cx: &mut Context<Self>| {
            let mut f = this.number_field("backing-volume", Field::BackingVolume, format!("{:.0}", b.gain * 100.0), "%", cx);
            if this.session.typed(Field::BackingVolume).is_none() {
                f = f.border_1().border_color(rgb(super::RULE)).bg(rgb(super::FIELD));
            }
            f
        };
        let mut start = self.number_field("backing-start", Field::BackingStart, number_text(b.offset_ms), "ms", cx);
        if self.session.typed(Field::BackingStart).is_none() {
            start = start.border_1().border_color(rgb(super::RULE)).bg(rgb(super::FIELD));
        }
        let found = self.session.last_found_tempo().filter(|(f, _)| *f == format!("{}.wav", b.name)).map(|(_, bpm)| bpm);
        let detect_label = found.map_or("Detect BPM".to_string(), |bpm| format!("{} BPM \u{21bb}", number_text(bpm)));
        let exporting = b.export;
        let muted = b.muted;
        Some(
            div()
                .id("backing-controls")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mt_1()
                .text_xs()
                .text_color(rgb(TEXT))
                .child(div().text_color(rgb(DIM)).child("Backing"))
                .child(div().max_w(px(160.0)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(b.name.clone()))
                .child(div().text_color(rgb(DIM)).child("Volume"))
                .child(gain_field(self, cx))
                .child(
                    self.button("backing-mute", if muted { "Muted" } else { "Mute" }, muted, BUTTON_ON, cx, |t, _| {
                        let r = t.session.toggle_backing_mute();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0)),
                )
                .child(div().text_color(rgb(DIM)).child("Start"))
                .child(start)
                .child(
                    self.button("backing-earlier", "\u{25c0}", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.nudge_backing_offset(-NUDGE_MS);
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Start the track 10 ms earlier".into())).into()),
                )
                .child(
                    self.button("backing-later", "\u{25b6}", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.nudge_backing_offset(NUDGE_MS);
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Start the track 10 ms later".into())).into()),
                )
                .child(
                    self.button("backing-detect", detect_label, false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.detect_backing_tempo();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Find the track's tempo again and show it, even after the notice was closed".into())).into()),
                )
                .child(
                    self.button(
                        "backing-export",
                        if exporting { "In export: Yes" } else { "In export: No" },
                        exporting,
                        BUTTON_ON,
                        cx,
                        move |t, _| {
                            let r = t.session.set_backing_export(!exporting);
                            t.session.note(r);
                        },
                    )
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Whether exporting the arrangement or the song mixes the backing track in".into())).into()),
                )
                .child(div().flex_1())
                .child(self.button("backing-load", "Replace\u{2026}", false, BUTTON_ON, cx, |t, cx| t.load_backing(cx)).text_xs().py(px(0.0)))
                .child(
                    self.button("backing-remove", "Remove", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.remove_backing();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Take the backing track out (Undo brings it back)".into())).into()),
                ),
        )
    }

    /// Under the loop strip, when there is a backing track: whether it plays with the loop, runs on or repeats, and from where.
    pub(super) fn loop_backing_row(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let b = self.session.backing()?;
        let (on, repeat) = (self.session.loop_backing(), self.session.loop_backing_repeats());
        let bar = (self.session.loop_backing_from_beats() / 4.0).floor() + 1.0;
        let note = if b.muted {
            "the track is muted (Mute on the arrangement panel)".to_string()
        } else if on {
            format!("{} from bar {} of the song: park the playhead in the Arrangement view to pick the part", b.name, number_text(bar))
        } else {
            format!("{} stays quiet in the Loop view", b.name)
        };
        Some(
            div()
                .id("loop-backing-row")
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mb_1()
                .text_xs()
                .child(div().text_color(rgb(DIM)).child("Backing"))
                .child(
                    self.button("loop-backing", if on { "On" } else { "Off" }, on, BUTTON_ON, cx, |t, _| {
                        let r = t.session.toggle_loop_backing();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| cx.new(|_| Tip("Play the backing track with the loop strip, in step".into())).into()),
                )
                .child(
                    self.button("loop-backing-repeat", if repeat { "Repeat section" } else { "Runs on" }, repeat, BUTTON_ON, cx, |t, _| {
                        let r = t.session.toggle_loop_backing_repeat();
                        t.session.note(r);
                    })
                    .text_xs()
                    .py(px(0.0))
                    .tooltip(|_, cx| {
                        cx.new(|_| {
                            Tip("Runs on: the track carries on under each trip around the loop. Repeat section: the same bars every trip".into())
                        })
                        .into()
                    }),
                )
                .child(div().text_color(rgb(DIM)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(note)),
        )
    }

    /// The track's waveform on the lane's bars: where it starts is its start nudge; it ends where the audio does. A click on it
    /// moves the playhead there.
    pub(super) fn backing_wave(&self, width: f32, bar_px: f32, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let b = self.session.backing()?;
        let info: Rc<BackingInfo> = self.session.backing_info()?;
        let px_per_sec = self.session.bpm() as f32 / 60.0 / 4.0 * bar_px;
        let start = (b.offset_ms / 1000.0) as f32 * px_per_sec;
        let len = info.secs as f32 * px_per_sec;
        let top = info.peaks.iter().copied().fold(0.0f32, f32::max).max(0.05);
        let color = Hsla::from(rgb(if b.muted { theme::SURFACE_HI } else { theme::TEAL_BLUE }));
        let wave = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let n = info.peaks.len();
                let cols = (len / 2.0) as usize;
                if n == 0 || cols == 0 {
                    return;
                }
                let (left, right) = (f32::from(bounds.origin.x), f32::from(bounds.origin.x) + f32::from(bounds.size.width));
                let (h, mid) = (f32::from(bounds.size.height), f32::from(bounds.origin.y) + f32::from(bounds.size.height) / 2.0);
                // only the columns in view: zoomed in far, the wave is tens of thousands of pixels wide
                let view = window.content_mask().bounds;
                let (vl, vr) = (f32::from(view.origin.x), f32::from(view.origin.x) + f32::from(view.size.width));
                let first = (((vl - left - start) / 2.0).floor().max(0.0)) as usize;
                let last = ((((vr - left - start) / 2.0).ceil().max(0.0)) as usize).min(cols);
                for c in first..last {
                    let x = left + start + c as f32 * 2.0;
                    if x < left || x + 1.5 > right {
                        continue;
                    }
                    let lo = c * n / cols;
                    let hi = ((c + 1) * n / cols).max(lo + 1).min(n);
                    let peak = info.peaks[lo..hi].iter().copied().fold(0.0f32, f32::max) / top;
                    let bar = (peak * h * 0.92).max(1.0);
                    window.paint_quad(fill(Bounds { origin: point(px(x), px(mid - bar / 2.0)), size: size(px(1.5), px(bar)) }, color));
                }
            },
        )
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right_0();
        let head = (self.session.view() == super::View::Arrangement && self.session.selected_pass().is_none())
            .then(|| self.session.playhead_beats())
            .flatten()
            .map(|beats| (beats as f32 / 4.0) * bar_px);
        let name = format!("{}{}", b.name, if b.muted { " (muted)" } else { "" });
        let mut row = div()
            .id("backing-wave")
            .relative()
            .flex_none()
            .w(px(width))
            .h(px(WAVE_H))
            .mb_1()
            .rounded_sm()
            .bg(rgb(PANEL))
            .border_1()
            .border_color(rgb(BG))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.menu = None;
                    this.playhead_drag = Some((SeekLane::Arrangement, ev.modifiers.shift));
                    this.seek_playhead(ev.position.x, ev.modifiers.shift);
                    cx.notify();
                }),
            )
            .child(wave)
            .child(div().absolute().top(px(1.0)).left(px(start.max(0.0) + 4.0)).text_xs().text_color(rgb(TEXT)).child(name));
        if let Some(x) = head {
            row = row.child(div().absolute().top_0().bottom_0().left(px(x)).w(px(2.0)).bg(rgb(PLAYHEAD)));
        }
        Some(row)
    }
}
