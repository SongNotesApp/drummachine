//! Typed values: a field takes keys one by one on the desktop (no pad plays while it is open) or a whole text on the phone, and
//! Enter applies it, limited to the allowed range with a message saying so. Every number the window shows can be typed here: the
//! tempo, the loop's bars, the recording delay, the pad count and a plugin's number settings, and a pad's name and a saved loop's name are typed too.
use super::Session;
use drummachine_core::bank::SavedId;
use drummachine_core::hotkeys::Modifiers;
use drummachine_core::model::{MAX_KEYS, Param};
use drummachine_core::time::Tempo;
use drummachine_core::{CoreError, Loop};
use weirdnet_audio_plugin::ParamKind;

/// The longest recording delay, in milliseconds.
pub const MAX_LATENCY_MS: f64 = 500.0;

/// A field a value can be typed into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The tempo in BPM (a point allowed).
    Tempo,
    /// The tempo found in an imported WAV, as the notice shows it (a point allowed). Enter sets the song's tempo to it.
    NoticeTempo,
    /// The loop's length in bars (whole bars).
    Bars,
    /// The recording delay in milliseconds (a point allowed).
    Latency,
    /// How many pads the project has (whole pads; fewer removes pads from the end, which Undo brings back).
    Pads,
    /// A number setting of the plugin at `index` on pad `pad` (a point and a minus sign allowed).
    Param { pad: usize, index: usize, name: &'static str },
    /// The name of pad `pad` (text).
    PadName { pad: usize },
    /// The name of the saved loop `id` in the loop bank (text).
    SavedName { id: SavedId },
    /// The backing track's volume in percent (a whole number, 0 to 200).
    BackingVolume,
    /// Where the backing track starts against the song, in milliseconds (a point and a minus sign allowed).
    BackingStart,
    /// Where the view's loop range starts: a bar, or bar.beat, from 1.
    LoopStart,
    /// Where the view's loop range ends (the bar line or beat it stops at): a bar, or bar.beat, from 1.
    LoopEnd,
}

impl Field {
    fn noun(self) -> String {
        match self {
            Field::Tempo => "tempo".into(),
            Field::NoticeTempo => "tempo from the WAV".into(),
            Field::Bars => "loop length".into(),
            Field::Latency => "recording delay".into(),
            Field::Pads => "pad count".into(),
            Field::Param { name, .. } => format!("value for {name}"),
            Field::PadName { .. } => "pad name".into(),
            Field::SavedName { .. } => "loop name".into(),
            Field::BackingVolume => "backing track volume".into(),
            Field::BackingStart => "backing track start".into(),
            Field::LoopStart => "loop start".into(),
            Field::LoopEnd => "loop end".into(),
        }
    }

    fn takes_point(self) -> bool {
        matches!(
            self,
            Field::Tempo | Field::NoticeTempo | Field::BackingStart | Field::Latency | Field::Param { .. } | Field::LoopStart | Field::LoopEnd
        )
    }

    fn takes_minus(self) -> bool {
        matches!(self, Field::Param { .. } | Field::BackingStart)
    }

    fn is_text(self) -> bool {
        matches!(self, Field::PadName { .. } | Field::SavedName { .. })
    }

    fn max_len(self) -> usize {
        match self {
            Field::PadName { .. } | Field::SavedName { .. } => 32,
            Field::Param { .. } => MAX_TYPED + 2, // a minus sign and a fraction, such as -59.125
            _ => MAX_TYPED,
        }
    }
}

const MAX_TYPED: usize = 7;

/// A number as a field shows it: no trailing zeros.
pub fn number_text(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        let s = format!("{v:.3}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn capitalised(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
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

    /// What a field takes, for its messages.
    fn example(&self, field: Field) -> String {
        match field {
            Field::Tempo | Field::NoticeTempo => "a number such as 96 or 92.5".into(),
            Field::Bars => format!("a whole number of bars from 1 to {}", Loop::MAX_BARS),
            Field::Latency => format!("milliseconds from 0 to {MAX_LATENCY_MS}"),
            Field::Pads => format!("a whole number of pads from 0 to {MAX_KEYS}"),
            Field::Param { pad, index, name } => match self.param_range(pad, index, name) {
                Some((min, max, _)) => format!("a number from {} to {}", number_text(min), number_text(max)),
                None => "a number".into(),
            },
            Field::BackingVolume => "a whole number of percent from 0 to 200".into(),
            Field::BackingStart => "milliseconds such as 40 or -12.5".into(),
            Field::LoopStart | Field::LoopEnd => "a bar such as 5, or bar.beat such as 5.3".into(),
            Field::PadName { .. } | Field::SavedName { .. } => "1 to 32 characters".into(),
        }
    }

    /// The range and unit of a number setting of a plugin (None when it is not a number or is gone).
    fn param_range(&self, pad: usize, index: usize, name: &str) -> Option<(f64, f64, &'static str)> {
        let p = self.params_of(pad, index).ok()?.into_iter().find(|p| p.name == name)?;
        matches!(p.kind, ParamKind::Float).then_some((p.min, p.max, p.unit))
    }

    /// The current value of `field` as it is typed (None for a field that does not exist or is not a number or a name).
    pub fn field_text(&self, field: Field) -> Option<String> {
        Some(match field {
            Field::Tempo => number_text(self.project.tempo.bpm),
            Field::NoticeTempo => number_text(self.tempo_notice.as_ref()?.bpm),
            Field::Bars => number_text(self.project.loop_.bars()),
            Field::Latency => number_text(self.settings.record.latency_ms),
            Field::Pads => self.pad_count().to_string(),
            Field::Param { pad, index, name } => match self.params_of(pad, index).ok()?.into_iter().find(|p| p.name == name)?.value {
                Param::Float(x) => number_text((x * 1000.0).round() / 1000.0),
                _ => return None,
            },
            Field::PadName { pad } => self.project.keys.get(pad)?.label.clone(),
            Field::SavedName { id } => self.project.bank.iter().find(|s| s.id == id)?.name.clone(),
            Field::BackingVolume => ((self.project.backing.as_ref()?.gain * 100.0).round() as u32).to_string(),
            Field::BackingStart => number_text(self.project.backing.as_ref()?.offset_ms),
            Field::LoopStart => super::position_text(self.loop_range()?.start_beats),
            Field::LoopEnd => super::position_text(self.loop_range()?.end_beats),
        })
    }

    /// Opens `field` holding its current value: held pads are released, and no pad key plays until Enter or Escape.
    pub fn begin_typing(&mut self, field: Field) {
        if self.learn.is_some() || self.conflict.is_some() {
            return;
        }
        let Some(text) = self.field_text(field) else { return };
        // a pad held now stays held: its sound can be heard while the value is typed (its key-up still reaches the tracker)
        self.typing = Some((field, text));
        self.message = Some(format!("Type a {}, Enter to apply, Escape to cancel", field.noun()));
    }

    /// Whether `text` could be a value of `field` (the characters it takes; the range is checked on Enter).
    fn well_formed(field: Field, text: &str) -> bool {
        if field.is_text() {
            return !text.is_empty() && text.chars().count() <= field.max_len();
        }
        let body = if field.takes_minus() { text.strip_prefix('-').unwrap_or(text) } else { text };
        !body.is_empty()
            && text.len() <= field.max_len()
            && body.chars().all(|c| c.is_ascii_digit() || (c == '.' && field.takes_point()))
            && body.matches('.').count() <= 1
    }

    /// Sets `field` from a whole text (the phone has no key-by-key field). Returns whether it was taken; text that is not a value
    /// of the field sets a message and returns false.
    pub fn apply_typed(&mut self, field: Field, text: &str) -> bool {
        let typed = text.trim();
        if !Self::well_formed(field, typed) {
            self.message = Some(format!("'{typed}' is not a {}; type {}", field.noun(), self.example(field)));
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
            self.message = Some(format!("{} unchanged", capitalised(&f.noun())));
        }
    }

    /// A key while a field is open: digits (and one point, or a leading minus, where the field takes one) type, a name takes
    /// letters, digits, spaces and - _ . ' too; Backspace deletes, Enter applies, Escape cancels, the rest is ignored (so no pad
    /// plays).
    pub(super) fn typing_key(&mut self, key: &str, mods: Modifiers) {
        let Some((field, text)) = self.typing.as_mut() else { return };
        let field = *field;
        if mods.control || mods.platform || mods.alt {
            return;
        }
        let full = text.chars().count() >= field.max_len();
        match key {
            "escape" => self.cancel_typing(),
            "enter" => self.commit_typing(),
            "backspace" => {
                text.pop();
            }
            "space" if field.is_text() && !full => text.push(' '),
            "." if field.takes_point() && !text.contains('.') && !full => text.push('.'),
            "-" if field.takes_minus() && text.is_empty() => text.push('-'),
            k if k.chars().count() == 1 && !full => {
                let c = k.chars().next().unwrap_or(' ');
                if c.is_ascii_digit() {
                    text.push(c);
                } else if field.is_text() && (c.is_alphanumeric() || "-_.'".contains(c)) {
                    text.extend(if mods.shift { c.to_uppercase().collect::<Vec<_>>() } else { vec![c] });
                }
            }
            _ => {}
        }
    }

    /// Applies the open field: held to the allowed range (with a message saying so); text that is not a value of the field is
    /// refused and the field stays open.
    fn commit_typing(&mut self) {
        let Some((field, text)) = self.typing.clone() else { return };
        let typed = text.trim();
        if typed.is_empty() {
            self.cancel_typing();
            return;
        }
        if let Field::PadName { pad } = field {
            self.typing = None;
            if self.rename_pad(pad, typed).is_ok() {
                self.message = Some(format!("Pad {} is {typed}", pad + 1));
            }
            return;
        }
        if matches!(field, Field::LoopStart | Field::LoopEnd) {
            self.typing = None;
            let r = if field == Field::LoopStart { self.type_loop_start(typed) } else { self.type_loop_end(typed) };
            self.note(r);
            return;
        }
        if let Field::SavedName { id } = field {
            self.typing = None;
            if let Err(e) = self.rename_saved(id, typed) {
                self.message = Some(e.to_string());
            }
            return;
        }
        let Some(value) =
            typed.parse::<f64>().ok().filter(|v| v.is_finite() && Self::well_formed(field, typed) && (field.takes_point() || v.fract() == 0.0))
        else {
            self.message = Some(format!("'{typed}' is not a {}; type {}", field.noun(), self.example(field)));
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
            Field::NoticeTempo => {
                let bpm = value.clamp(Tempo::MIN_BPM, Tempo::MAX_BPM);
                if self.use_notice_tempo(bpm).is_ok() && bpm != value {
                    self.message = Some(format!("Tempo limited to {bpm} BPM (allowed {} to {})", Tempo::MIN_BPM, Tempo::MAX_BPM));
                }
            }
            Field::Bars => {
                let bars = value.clamp(1.0, f64::from(Loop::MAX_BARS)) as u16;
                if self.set_bars(bars).is_ok() && f64::from(bars) != value {
                    self.message = Some(format!("Loop limited to {bars} bars (allowed 1 to {})", Loop::MAX_BARS));
                }
            }
            Field::Latency => {
                let ms = value.clamp(0.0, MAX_LATENCY_MS);
                self.set_latency_ms(ms);
                self.message = Some(if ms != value {
                    format!("Recording delay limited to {} ms (allowed 0 to {MAX_LATENCY_MS})", number_text(ms))
                } else {
                    format!("Recording delay {} ms", number_text(ms))
                });
            }
            Field::Pads => {
                let n = value.clamp(0.0, MAX_KEYS as f64) as usize;
                let before = self.pad_count();
                if self.set_pad_count(n).is_ok() {
                    self.message = Some(match (n as f64 != value, n < before) {
                        (true, _) => format!("Pads limited to {n} (allowed 0 to {MAX_KEYS})"),
                        (false, true) => format!("{n} pads: removed {} from the end (Undo brings them back)", before - n),
                        (false, false) => format!("{n} pads"),
                    });
                }
            }
            Field::Param { pad, index, name } => {
                let Some((min, max, unit)) = self.param_range(pad, index, name) else { return };
                let x = value.clamp(min, max);
                if self.set_param(pad, index, name, Param::Float(x)).is_ok() {
                    let unit = if unit.is_empty() { String::new() } else { format!(" {unit}") };
                    self.message = Some(if x != value {
                        format!("{name} limited to {}{unit} (allowed {} to {})", number_text(x), number_text(min), number_text(max))
                    } else {
                        format!("{name} {}{unit}", number_text(x))
                    });
                }
            }
            Field::BackingVolume => {
                let pct = value.clamp(0.0, 200.0);
                if self.set_backing_gain((pct / 100.0) as f32).is_ok() {
                    self.message = Some(if pct != value {
                        format!("Backing track volume limited to {pct}% (allowed 0 to 200)")
                    } else {
                        format!("Backing track volume {pct}%")
                    });
                }
            }
            Field::BackingStart => {
                let _ = self.set_backing_offset_ms(value);
            }
            Field::PadName { .. } | Field::SavedName { .. } | Field::LoopStart | Field::LoopEnd => {}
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

    /// Clones bar `bar` (from 0) into a new bar right after it, so the loop grows by one bar (up to 16). Undoable.
    pub fn clone_bar(&mut self, bar: u16) -> Result<(), CoreError> {
        self.edit("cloning the bar", |s| {
            s.discard_recording();
            s.project.clone_bar(bar)
        })?;
        let bars = self.bars();
        self.message = Some(format!("Cloned bar {} into bar {} (the loop is {bars} bars)", bar + 1, bar + 2));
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
