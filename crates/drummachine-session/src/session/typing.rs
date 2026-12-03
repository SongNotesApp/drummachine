//! Typed values: a field takes digits key by key on the desktop (no pad plays while it is open) or a whole text on the phone, and
//! Enter applies it, limited to the allowed range with a message saying so. The tempo and the loop's bars are typed here.
use super::Session;
use drummachine_core::hotkeys::Modifiers;
use drummachine_core::time::Tempo;
use drummachine_core::{CoreError, Loop};

/// A field a value can be typed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The tempo in BPM (a point allowed).
    Tempo,
    /// The loop's length in bars (whole bars).
    Bars,
}

impl Field {
    fn noun(self) -> &'static str {
        match self {
            Field::Tempo => "tempo",
            Field::Bars => "loop length",
        }
    }

    fn example(self) -> &'static str {
        match self {
            Field::Tempo => "a number such as 96 or 92.5",
            Field::Bars => "a whole number of bars such as 2",
        }
    }

    fn takes_point(self) -> bool {
        matches!(self, Field::Tempo)
    }
}

const MAX_TYPED: usize = 7;

fn number_text(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }
}

impl Session {
    /// The field being typed into and its text, if one is open.
    pub fn typing(&self) -> Option<(Field, &str)> {
        self.typing.as_ref().map(|(f, t)| (*f, t.as_str()))
    }

    /// The text of `field` while it is open.
    pub fn typed(&self, field: Field) -> Option<&str> {
        self.typing().filter(|(f, _)| *f == field).map(|(_, t)| t)
    }

    /// Opens `field` holding its current value: held pads are released, and no pad key plays until Enter or Escape.
    pub fn begin_typing(&mut self, field: Field) {
        if self.learn.is_some() || self.conflict.is_some() {
            return;
        }
        self.tracker.focus_lost(&mut self.scratch);
        self.dispatch();
        let text = match field {
            Field::Tempo => number_text(self.project.tempo.bpm),
            Field::Bars => number_text(self.project.loop_.bars()),
        };
        self.typing = Some((field, text));
        self.message = Some(format!("Type a {}, Enter to apply, Escape to cancel", field.noun()));
    }

    /// Sets `field` from a whole text (the phone has no key-by-key field). Returns whether it was taken; text that is not a number
    /// sets a message and returns false.
    pub fn apply_typed(&mut self, field: Field, text: &str) -> bool {
        let typed = text.trim();
        if typed.is_empty() || typed.len() > MAX_TYPED || !typed.chars().all(|c| c.is_ascii_digit() || (c == '.' && field.takes_point())) {
            self.message = Some(format!("'{typed}' is not a {}; type {}", field.noun(), field.example()));
            return false;
        }
        self.typing = Some((field, typed.to_string()));
        self.commit_typing();
        let accepted = self.typing.is_none();
        self.typing = None;
        accepted
    }

    /// Leaves the open field without changing anything.
    pub fn cancel_typing(&mut self) {
        if let Some((f, _)) = self.typing.take() {
            let noun = f.noun();
            self.message = Some(format!("{}{} unchanged", noun[..1].to_uppercase(), &noun[1..]));
        }
    }

    /// A key while a field is open: digits (and one point where it takes one) type, Backspace deletes, Enter applies, Escape
    /// cancels, the rest is ignored (so no pad plays).
    pub(super) fn typing_key(&mut self, key: &str, mods: Modifiers) {
        let Some((field, text)) = self.typing.as_mut() else { return };
        if mods.control || mods.platform || mods.alt {
            return;
        }
        match key {
            "escape" => self.cancel_typing(),
            "enter" => self.commit_typing(),
            "backspace" => {
                text.pop();
            }
            "." if field.takes_point() && !text.contains('.') && text.len() < MAX_TYPED => text.push('.'),
            k if k.len() == 1 && k.as_bytes()[0].is_ascii_digit() && text.len() < MAX_TYPED => text.push_str(k),
            _ => {}
        }
    }

    /// Applies the open field: held to the allowed range (with a message saying so); text that is not a number is refused and the
    /// field stays open.
    fn commit_typing(&mut self) {
        let Some((field, text)) = self.typing.clone() else { return };
        let typed = text.trim();
        if typed.is_empty() {
            self.cancel_typing();
            return;
        }
        let Some(value) = typed.parse::<f64>().ok().filter(|v| v.is_finite() && (field.takes_point() || v.fract() == 0.0)) else {
            self.message = Some(format!("'{typed}' is not a {}; type {}", field.noun(), field.example()));
            return;
        };
        self.typing = None;
        match field {
            Field::Tempo => {
                let bpm = value.clamp(Tempo::MIN_BPM, Tempo::MAX_BPM);
                match self.set_bpm(bpm) {
                    Ok(()) if bpm != value => {
                        self.message = Some(format!("Tempo limited to {bpm} BPM (allowed {} to {})", Tempo::MIN_BPM, Tempo::MAX_BPM))
                    }
                    Ok(()) => self.message = Some(format!("Tempo {bpm} BPM")),
                    Err(_) => {}
                }
            }
            Field::Bars => {
                let bars = value.clamp(1.0, f64::from(Loop::MAX_BARS)) as u16;
                if self.set_bars(bars).is_ok() && f64::from(bars) != value {
                    self.message = Some(format!("Loop limited to {bars} bars (allowed 1 to {})", Loop::MAX_BARS));
                }
            }
        }
    }

    /// Sets the loop's length in bars: what plays and what the next recording builds on take that length (the step pattern, or the
    /// newest pass, repeats into new bars and is cut where the loop is shorter). A recording in progress is discarded. Recorded
    /// passes keep their own length, and the song still plays them all.
    pub fn set_bars(&mut self, bars: u16) -> Result<(), CoreError> {
        self.edit("the loop length change", |s| {
            s.discard_recording();
            s.project.set_loop_bars(bars)
        })?;
        let secs = f64::from(self.project.loop_.beats) * 60.0 / self.project.tempo.bpm;
        self.message =
            Some(format!("Loop: {bars} bar{} ({secs:.2} s at {} BPM)", if bars == 1 { "" } else { "s" }, number_text(self.project.tempo.bpm)));
        Ok(())
    }

    /// The loop's length in whole bars, rounded up (a loop of an odd number of beats shows as the bars it reaches into).
    pub fn bars(&self) -> u16 {
        self.project.loop_.beats.div_ceil(drummachine_core::BEATS_PER_BAR)
    }

    /// Moves the loop's length by whole bars.
    pub fn nudge_bars(&mut self, by: i32) -> Result<(), CoreError> {
        let bars = (i32::from(self.bars()) + by).clamp(1, i32::from(Loop::MAX_BARS)) as u16;
        self.set_bars(bars)
    }

    // ---- the tempo field, as it was before typed fields were general ----

    /// The tempo field text while it is being edited (None when it is not).
    pub fn bpm_editing(&self) -> Option<&str> {
        self.typed(Field::Tempo)
    }

    /// Starts typing a tempo.
    pub fn begin_bpm_edit(&mut self) {
        self.begin_typing(Field::Tempo)
    }

    /// Sets the tempo from text (see [`Session::apply_typed`]).
    pub fn apply_bpm_text(&mut self, text: &str) -> bool {
        self.apply_typed(Field::Tempo, text)
    }

    /// Leaves the tempo field without changing the tempo.
    pub fn cancel_bpm_edit(&mut self) {
        if self.typed(Field::Tempo).is_some() {
            self.cancel_typing();
        }
    }
}
