//! The text of an open edit field: the caret, the selection, and a click that places the caret.

use super::{DrumMachine as App, PLAYHEAD, TEXT};
use gpui::{AnyElement, Context, IntoElement, ParentElement, Pixels, Styled, Window, canvas, div, px, rgb};

impl App {
    /// The open field's text with its selection shaded and a solid caret, and a canvas that records where the text is, so a click
    /// can say which character it is on.
    pub(super) fn field_text(&self, text: &str, cx: &mut Context<App>) -> AnyElement {
        let (caret, anchor) = self.session.typing_caret().unwrap_or((0, 0));
        let (lo, hi) = (caret.min(anchor), caret.max(anchor));
        let part = |from: usize, to: usize| -> String { text.chars().skip(from).take(to - from).collect() };
        let n = text.chars().count();
        let entity = cx.entity();
        div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .child(div().child(part(0, lo)))
            .child(div().bg(rgb(PLAYHEAD)).text_color(rgb(super::BG)).child(part(lo, hi)))
            .child(div().w(px(1.0)).h(px(14.0)).bg(rgb(if caret == anchor { TEXT } else { PLAYHEAD })).mx(px(-0.5)))
            .child(div().child(part(hi, n)))
            .child(
                canvas(
                    move |bounds, _, cx| {
                        entity.update(cx, |this, _| this.field_bounds = bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .left_0(),
            )
            .into_any_element()
    }

    /// The character of the open field's text that x lands before.
    pub(super) fn field_index_at(&self, x: Pixels, window: &Window) -> usize {
        let Some((_, text)) = self.session.typing() else { return 0 };
        if text.is_empty() {
            return 0;
        }
        let style = window.text_style();
        let run = style.to_run(text.len());
        let shaped = window.text_system().shape_line(text.to_string().into(), px(14.0), &[run], None);
        let (width, shown) = (f32::from(shaped.width), f32::from(self.field_bounds.size.width) - 1.0);
        if width <= 0.0 || shown <= 0.0 {
            return text.chars().count();
        }
        let rel = (f32::from(x) - f32::from(self.field_bounds.origin.x)).clamp(0.0, shown) * width / shown;
        let byte = shaped.closest_index_for_x(px(rel)).min(text.len());
        text[..byte].chars().count()
    }
}
