//! Hotkeys: the pure input rules between a front end's key events and pad presses. No UI types, no platform code.
//!
//! A front end (GPUI today) feeds [`HotkeyTracker`] its key-down, key-up, modifier-change and focus events and gets
//! [`PadEvent`]s back. The rules come from P0 spikes 5 and 6 (`docs/spikes/gpui-window.md`):
//!
//! * **Repeats are suppressed.** X11 reports `is_held = false` on every autorepeat, Wayland reports `true`, so the tracker
//!   never trusts the flag: a key-down for a key already held does nothing.
//! * **Stuck-key release rule** (decided by m3talsmith, question 29). A key-up can name a different key than its key-down when a
//!   modifier changes in between (Czech layout: down `"4"` with shift, up `"ccaron"` after shift is released). So every held
//!   pad is released on focus loss and on any modifier change, and a key released by the rule is ignored if the system keeps
//!   repeating it, until a key-up arrives (a key-up that names no held key clears the oldest such entry).
//! * **Shortcuts are not pads.** A key-down with control, alt or platform held is a shortcut and never presses a pad. Shift is
//!   allowed because some layouts need it for digits. Pad bindings themselves never use modifiers.
//! * **Escape is the panic key**: it releases everything and reports [`PadEvent::Panic`].
//!
//! Key names are the strings GPUI reports (`"a"`, `";"`, `"space"`), compared in lower case.

use std::collections::BTreeMap;

/// A pad's number, from 0. Pad 1 in the interface is `PadId(0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PadId(pub u16);

/// Modifier keys held at the time of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub control: bool,
    pub shift: bool,
    pub alt: bool,
    /// Cmd on macOS, the Windows key, or Super on Linux.
    pub platform: bool,
}

impl Modifiers {
    /// No modifier held.
    pub const NONE: Modifiers = Modifiers { control: false, shift: false, alt: false, platform: false };

    /// Whether a shortcut modifier (anything but shift) is held.
    pub fn is_shortcut(self) -> bool {
        self.control || self.alt || self.platform
    }
}

/// What the tracker tells the engine side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadEvent {
    /// A pad goes down. The sound starts in the next audio block.
    Press(PadId),
    /// A pad goes up. Gate pads stop; one-shot pads ignore it (the engine decides, not this module).
    Release(PadId),
    /// Escape: stop all sound. Every held pad was released before this, in the same call.
    Panic,
}

/// Why a binding was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    /// A modifier, Space, Escape, Enter, Tab, an arrow or a function key, which belong to shortcuts.
    Reserved(String),
    /// The key is already bound to another pad.
    InUse(PadId),
    /// Not a single key name.
    Empty,
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BindError::Reserved(k) => write!(f, "{k:?} is reserved for shortcuts and cannot be a pad key"),
            BindError::InUse(p) => write!(f, "that key already plays pad {}", p.0 + 1),
            BindError::Empty => write!(f, "no key given"),
        }
    }
}

impl std::error::Error for BindError {}

/// Whether `key` (lower case) may never be a pad binding.
pub fn is_reserved(key: &str) -> bool {
    matches!(
        key,
        "space"
            | "escape"
            | "enter"
            | "tab"
            | "backspace"
            | "delete"
            | "up"
            | "down"
            | "left"
            | "right"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
            | "shift"
            | "control"
            | "ctrl"
            | "alt"
            | "platform"
            | "cmd"
            | "super"
            | "capslock"
    ) || is_function_key(key)
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f').is_some_and(|n| !n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Which key plays which pad. Plain keys only.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HotkeyMap {
    keys: BTreeMap<String, PadId>,
}

impl HotkeyMap {
    /// An empty map.
    pub fn new() -> Self {
        HotkeyMap::default()
    }

    /// The default QWERTY layout for `pads` pads (up to 32, more pads get no default key). Pad 1 is the bottom left.
    ///
    /// 1 to 4: `z x c v`. 5 to 8: `a s d f`. 9 to 12: `q w e r`. 13 to 16: `1 2 3 4`. 17 to 20: `m , . /`. 21 to 24: `j k l ;`.
    /// 25 to 28: `u i o p`. 29 to 32: `7 8 9 0`. The first 16 are the left hand, the next 16 the right hand.
    pub fn default_qwerty(pads: u16) -> Self {
        const ROWS: [[&str; 4]; 8] = [
            ["z", "x", "c", "v"],
            ["a", "s", "d", "f"],
            ["q", "w", "e", "r"],
            ["1", "2", "3", "4"],
            ["m", ",", ".", "/"],
            ["j", "k", "l", ";"],
            ["u", "i", "o", "p"],
            ["7", "8", "9", "0"],
        ];
        let mut map = HotkeyMap::new();
        for (i, key) in ROWS.iter().flatten().enumerate().take(usize::from(pads.min(32))) {
            map.keys.insert((*key).to_string(), PadId(i as u16));
        }
        map
    }

    /// Binds `key` to `pad`, replacing the pad's earlier key. Refused for reserved keys and for keys another pad uses.
    pub fn bind(&mut self, key: &str, pad: PadId) -> Result<(), BindError> {
        let key = key.trim().to_lowercase();
        if key.is_empty() {
            return Err(BindError::Empty);
        }
        if is_reserved(&key) {
            return Err(BindError::Reserved(key));
        }
        if let Some(&other) = self.keys.get(&key)
            && other != pad
        {
            return Err(BindError::InUse(other));
        }
        self.keys.retain(|_, p| *p != pad);
        self.keys.insert(key, pad);
        Ok(())
    }

    /// Gives `key` to `pad` and hands the key `pad` had to the pad that owned `key` (the "swap" answer to [`BindError::InUse`]).
    pub fn bind_swapping(&mut self, key: &str, pad: PadId) -> Result<(), BindError> {
        let key = key.trim().to_lowercase();
        match self.bind(&key, pad) {
            Err(BindError::InUse(other)) => {
                let mine = self.key_of(pad).map(str::to_string);
                self.keys.remove(&key);
                self.keys.retain(|_, p| *p != pad);
                self.keys.insert(key, pad);
                if let Some(mine) = mine {
                    self.keys.insert(mine, other);
                }
                Ok(())
            }
            other => other,
        }
    }

    /// Removes a pad's key.
    pub fn unbind(&mut self, pad: PadId) {
        self.keys.retain(|_, p| *p != pad);
    }

    /// The pad a key plays.
    pub fn pad_for(&self, key: &str) -> Option<PadId> {
        self.keys.get(key).copied()
    }

    /// The key a pad has, for the label on the pad.
    pub fn key_of(&self, pad: PadId) -> Option<&str> {
        self.keys.iter().find(|(_, p)| **p == pad).map(|(k, _)| k.as_str())
    }

    /// Every binding, as a key and its pad.
    pub fn bindings(&self) -> impl Iterator<Item = (&str, PadId)> {
        self.keys.iter().map(|(k, p)| (k.as_str(), *p))
    }

    /// How many keys are bound.
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    /// Whether nothing is bound.
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

#[derive(Debug, Clone)]
struct Held {
    key: String,
    pad: PadId,
    /// The modifier state when the key went down.
    down_with: Modifiers,
}

/// The most keys remembered as released-by-rule. More than a hand can hold.
const MAX_SUPPRESSED: usize = 16;

/// Turns key events into pad events and enforces the stuck-key rules. One per window.
#[derive(Debug, Clone, Default)]
pub struct HotkeyTracker {
    map: HotkeyMap,
    held: Vec<Held>,
    /// Keys released by the modifier rule that the system may still repeat, oldest first.
    suppressed: Vec<String>,
    modifiers: Modifiers,
}

impl HotkeyTracker {
    /// A tracker over `map`.
    pub fn new(map: HotkeyMap) -> Self {
        HotkeyTracker { map, ..Default::default() }
    }

    /// The map in use.
    pub fn map(&self) -> &HotkeyMap {
        &self.map
    }

    /// Replaces the map (after rebinding). Held pads are released first, into `out`.
    pub fn set_map(&mut self, map: HotkeyMap, out: &mut Vec<PadEvent>) {
        self.release_all(out);
        self.suppressed.clear();
        self.map = map;
    }

    /// Whether a pad is held down by a key.
    pub fn is_held(&self, pad: PadId) -> bool {
        self.held.iter().any(|h| h.pad == pad)
    }

    /// How many pads are held.
    pub fn held_count(&self) -> usize {
        self.held.len()
    }

    /// A key-down. `is_held` is the front end's repeat flag, which is not trusted (see the module docs).
    pub fn key_down(&mut self, key: &str, mods: Modifiers, is_held: bool, out: &mut Vec<PadEvent>) {
        let key = lower(key);
        self.modifiers = mods;
        if key == "escape" {
            self.release_all(out);
            self.suppressed.clear();
            out.push(PadEvent::Panic);
            return;
        }
        if is_held || mods.is_shortcut() {
            return;
        }
        if self.suppressed.contains(&key) || self.held.iter().any(|h| h.key == key) {
            return;
        }
        let Some(pad) = self.map.pad_for(&key) else { return };
        self.held.push(Held { key, pad, down_with: mods });
        out.push(PadEvent::Press(pad));
    }

    /// A key-up, with the modifier state at the time of the event.
    pub fn key_up(&mut self, key: &str, mods: Modifiers, out: &mut Vec<PadEvent>) {
        let key = lower(key);
        self.modifiers = mods;
        if let Some(i) = self.held.iter().position(|h| h.key == key) {
            let h = self.held.remove(i);
            out.push(PadEvent::Release(h.pad));
            return;
        }
        if let Some(i) = self.suppressed.iter().position(|k| *k == key) {
            self.suppressed.remove(i);
            return;
        }
        // A key-up that names no held key: the key was held under another name (the modifier changed in between).
        // Release anything pressed under a different modifier state, and forget the oldest key the rule already released.
        self.release_where(out, |h| h.down_with != mods);
        if !self.suppressed.is_empty() {
            self.suppressed.remove(0);
        }
    }

    /// The modifier state changed. Every pad held under a different state is released.
    pub fn modifiers_changed(&mut self, mods: Modifiers, out: &mut Vec<PadEvent>) {
        if mods == self.modifiers {
            return;
        }
        self.modifiers = mods;
        let released = self.release_where(out, |h| h.down_with != mods);
        for key in released {
            if self.suppressed.len() == MAX_SUPPRESSED {
                self.suppressed.remove(0);
            }
            self.suppressed.push(key);
        }
    }

    /// The window lost focus or was deactivated. Everything is released and forgotten.
    pub fn focus_lost(&mut self, out: &mut Vec<PadEvent>) {
        self.release_all(out);
        self.suppressed.clear();
        self.modifiers = Modifiers::NONE;
    }

    fn release_all(&mut self, out: &mut Vec<PadEvent>) {
        self.release_where(out, |_| true);
    }

    /// Releases the held pads `pred` selects, in the order they went down. Returns their keys.
    fn release_where(&mut self, out: &mut Vec<PadEvent>, pred: impl Fn(&Held) -> bool) -> Vec<String> {
        let mut keys = Vec::new();
        self.held.retain(|h| {
            if pred(h) {
                out.push(PadEvent::Release(h.pad));
                keys.push(h.key.clone());
                false
            } else {
                true
            }
        });
        keys
    }
}

fn lower(key: &str) -> String {
    key.trim().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIFT: Modifiers = Modifiers { control: false, shift: true, alt: false, platform: false };
    const CTRL: Modifiers = Modifiers { control: true, shift: false, alt: false, platform: false };

    fn tracker() -> HotkeyTracker {
        HotkeyTracker::new(HotkeyMap::default_qwerty(16))
    }

    fn down(t: &mut HotkeyTracker, key: &str) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.key_down(key, t.modifiers, false, &mut out);
        out
    }

    fn down_with(t: &mut HotkeyTracker, key: &str, mods: Modifiers) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.key_down(key, mods, false, &mut out);
        out
    }

    fn up(t: &mut HotkeyTracker, key: &str) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.key_up(key, t.modifiers, &mut out);
        out
    }

    fn mods(t: &mut HotkeyTracker, m: Modifiers) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.modifiers_changed(m, &mut out);
        out
    }

    fn focus_lost(t: &mut HotkeyTracker) -> Vec<PadEvent> {
        let mut out = Vec::new();
        t.focus_lost(&mut out);
        out
    }

    #[test]
    fn default_layout_matches_the_plan() {
        let m = HotkeyMap::default_qwerty(16);
        assert_eq!(m.len(), 16);
        assert_eq!(m.pad_for("z"), Some(PadId(0)));
        assert_eq!(m.pad_for("v"), Some(PadId(3)));
        assert_eq!(m.pad_for("a"), Some(PadId(4)));
        assert_eq!(m.pad_for("f"), Some(PadId(7)));
        assert_eq!(m.pad_for("q"), Some(PadId(8)));
        assert_eq!(m.pad_for("1"), Some(PadId(12)));
        assert_eq!(m.pad_for("4"), Some(PadId(15)));
        assert_eq!(m.pad_for("j"), None, "pads 21 and up are the right hand and need 32 pads");
        assert_eq!(m.key_of(PadId(0)), Some("z"));
    }

    #[test]
    fn eight_pads_use_the_two_bottom_rows_and_32_use_both_hands() {
        let m8 = HotkeyMap::default_qwerty(8);
        assert_eq!(m8.len(), 8);
        assert_eq!(m8.pad_for("q"), None);
        let m32 = HotkeyMap::default_qwerty(32);
        assert_eq!(m32.len(), 32);
        assert_eq!(m32.pad_for("m"), Some(PadId(16)));
        assert_eq!(m32.pad_for(";"), Some(PadId(23)));
        assert_eq!(m32.pad_for("0"), Some(PadId(31)));
        assert_eq!(HotkeyMap::default_qwerty(40).len(), 32, "more than 32 pads get no default key");
        let keys: std::collections::BTreeSet<_> = (0..32).filter_map(|p| m32.key_of(PadId(p))).collect();
        assert_eq!(keys.len(), 32, "no key is used twice");
    }

    #[test]
    fn press_then_release() {
        let mut t = tracker();
        assert_eq!(down(&mut t, "a"), vec![PadEvent::Press(PadId(4))]);
        assert!(t.is_held(PadId(4)));
        assert_eq!(up(&mut t, "a"), vec![PadEvent::Release(PadId(4))]);
        assert_eq!(t.held_count(), 0);
    }

    #[test]
    fn key_names_are_case_insensitive_and_unbound_keys_do_nothing() {
        let mut t = tracker();
        assert_eq!(down(&mut t, "A"), vec![PadEvent::Press(PadId(4))]);
        assert_eq!(up(&mut t, "A"), vec![PadEvent::Release(PadId(4))]);
        assert!(down(&mut t, "y").is_empty());
        assert!(up(&mut t, "y").is_empty());
    }

    #[test]
    fn x11_style_repeats_without_the_flag_do_not_retrigger() {
        let mut t = tracker();
        assert_eq!(down(&mut t, "a").len(), 1);
        for _ in 0..14 {
            assert!(down(&mut t, "a").is_empty(), "is_held is false on X11, the held set still catches it");
        }
        assert_eq!(up(&mut t, "a"), vec![PadEvent::Release(PadId(4))]);
        assert_eq!(down(&mut t, "a").len(), 1, "a fresh press after the release sounds again");
    }

    #[test]
    fn wayland_style_repeats_with_the_flag_are_ignored() {
        let mut t = tracker();
        let mut out = Vec::new();
        t.key_down("a", Modifiers::NONE, false, &mut out);
        t.key_down("a", Modifiers::NONE, true, &mut out);
        t.key_down("a", Modifiers::NONE, true, &mut out);
        assert_eq!(out, vec![PadEvent::Press(PadId(4))]);
    }

    #[test]
    fn a_held_flag_on_a_first_down_is_still_ignored() {
        let mut t = tracker();
        let mut out = Vec::new();
        t.key_down("a", Modifiers::NONE, true, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn chords_press_each_pad_and_release_in_any_order() {
        let mut t = tracker();
        for k in ["a", "s", "d", "f"] {
            assert_eq!(down(&mut t, k).len(), 1);
        }
        assert_eq!(t.held_count(), 4);
        assert_eq!(up(&mut t, "d"), vec![PadEvent::Release(PadId(6))]);
        assert_eq!(up(&mut t, "a"), vec![PadEvent::Release(PadId(4))]);
        assert_eq!(up(&mut t, "f"), vec![PadEvent::Release(PadId(7))]);
        assert_eq!(up(&mut t, "s"), vec![PadEvent::Release(PadId(5))]);
        assert_eq!(t.held_count(), 0);
    }

    #[test]
    fn focus_loss_releases_everything() {
        let mut t = tracker();
        down(&mut t, "a");
        down(&mut t, "s");
        assert_eq!(focus_lost(&mut t), vec![PadEvent::Release(PadId(4)), PadEvent::Release(PadId(5))]);
        assert_eq!(t.held_count(), 0);
        assert!(focus_lost(&mut t).is_empty(), "nothing left to release");
        // The key-ups that arrive later (or never) change nothing.
        assert!(up(&mut t, "a").is_empty());
    }

    #[test]
    fn focus_loss_forgets_keys_released_by_the_modifier_rule() {
        let mut t = tracker();
        down(&mut t, "a");
        mods(&mut t, SHIFT);
        focus_lost(&mut t);
        assert_eq!(down(&mut t, "a").len(), 1, "after refocus the key plays again");
    }

    #[test]
    fn czech_case_a_modifier_change_between_down_and_up_does_not_stick() {
        // Spike 5: key-down "4" with shift held, shift released, key-up named "ccaron".
        let mut t = tracker();
        assert_eq!(down_with(&mut t, "4", SHIFT), vec![PadEvent::Press(PadId(15))]);
        assert_eq!(mods(&mut t, Modifiers::NONE), vec![PadEvent::Release(PadId(15))], "the modifier change releases the pad");
        assert_eq!(t.held_count(), 0);
        assert!(up(&mut t, "ccaron").is_empty(), "the stray key-up changes nothing");
        assert_eq!(down(&mut t, "4").len(), 1, "and the pad is free for the next press");
    }

    #[test]
    fn autorepeat_after_a_modifier_release_does_not_retrigger() {
        let mut t = tracker();
        down_with(&mut t, "4", SHIFT);
        mods(&mut t, Modifiers::NONE);
        for _ in 0..5 {
            assert!(down(&mut t, "4").is_empty(), "the system still repeats the key it thinks is held");
        }
        assert!(up(&mut t, "4").is_empty(), "its real key-up only clears the guard");
        assert_eq!(down(&mut t, "4").len(), 1);
    }

    #[test]
    fn a_stray_key_up_releases_a_pad_pressed_under_another_modifier_state() {
        // The modifier event never arrived (some platforms skip it), but the key-up reports the new state.
        let mut t = tracker();
        down_with(&mut t, "4", SHIFT);
        let mut out = Vec::new();
        t.key_up("ccaron", Modifiers::NONE, &mut out);
        assert_eq!(out, vec![PadEvent::Release(PadId(15))]);
        assert_eq!(t.held_count(), 0);
    }

    #[test]
    fn a_stray_key_up_leaves_pads_pressed_under_the_same_state_alone() {
        let mut t = tracker();
        down(&mut t, "a");
        assert!(up(&mut t, "unrelated").is_empty());
        assert!(t.is_held(PadId(4)));
    }

    #[test]
    fn pressing_a_modifier_while_a_pad_is_held_releases_it() {
        let mut t = tracker();
        down(&mut t, "a");
        assert_eq!(mods(&mut t, SHIFT), vec![PadEvent::Release(PadId(4))]);
        assert!(mods(&mut t, SHIFT).is_empty(), "no change, no event");
    }

    #[test]
    fn a_pad_pressed_after_the_modifier_change_is_not_released_by_it() {
        let mut t = tracker();
        mods(&mut t, SHIFT);
        assert_eq!(down_with(&mut t, "s", SHIFT).len(), 1);
        assert!(mods(&mut t, SHIFT).is_empty());
        assert_eq!(mods(&mut t, Modifiers::NONE), vec![PadEvent::Release(PadId(5))]);
    }

    #[test]
    fn shortcut_modifiers_never_press_pads() {
        let mut t = tracker();
        assert!(down_with(&mut t, "a", CTRL).is_empty());
        assert!(down_with(&mut t, "a", Modifiers { alt: true, ..Modifiers::NONE }).is_empty());
        assert!(down_with(&mut t, "a", Modifiers { platform: true, ..Modifiers::NONE }).is_empty());
        assert_eq!(t.held_count(), 0);
    }

    #[test]
    fn escape_is_the_panic_key() {
        let mut t = tracker();
        down(&mut t, "a");
        down(&mut t, "z");
        let out = down(&mut t, "escape");
        assert_eq!(out, vec![PadEvent::Release(PadId(4)), PadEvent::Release(PadId(0)), PadEvent::Panic]);
        assert_eq!(t.held_count(), 0);
        assert_eq!(down(&mut t, "escape"), vec![PadEvent::Panic], "panic with nothing held still stops the sound");
    }

    #[test]
    fn rebinding_moves_a_pad_to_a_new_key() {
        let mut m = HotkeyMap::default_qwerty(8);
        assert_eq!(m.bind("k", PadId(0)), Ok(()));
        assert_eq!(m.pad_for("k"), Some(PadId(0)));
        assert_eq!(m.pad_for("z"), None, "the pad's old key is free");
        assert_eq!(m.key_of(PadId(0)), Some("k"));
        assert_eq!(m.len(), 8);
        let mut t = HotkeyTracker::new(m);
        assert_eq!(down(&mut t, "k"), vec![PadEvent::Press(PadId(0))]);
        assert!(down(&mut t, "z").is_empty());
    }

    #[test]
    fn rebinding_refuses_reserved_keys_and_keys_in_use() {
        let mut m = HotkeyMap::default_qwerty(8);
        for k in ["space", "Escape", "enter", "tab", "up", "F5", "f12", "shift", "ctrl"] {
            assert!(matches!(m.bind(k, PadId(0)), Err(BindError::Reserved(_))), "{k}");
        }
        assert_eq!(m.bind("a", PadId(0)), Err(BindError::InUse(PadId(4))));
        assert_eq!(m.bind("  ", PadId(0)), Err(BindError::Empty));
        assert_eq!(m.bind("z", PadId(0)), Ok(()), "binding a pad to its own key is fine");
        assert_eq!(m.len(), 8);
        // "f" is a letter, not a function key.
        assert!(m.pad_for("f").is_some());
        assert!(!is_reserved("f"));
        assert!(!is_reserved("f1x"));
    }

    #[test]
    fn swapping_exchanges_two_pads_keys() {
        let mut m = HotkeyMap::default_qwerty(8);
        assert_eq!(m.bind_swapping("a", PadId(0)), Ok(()));
        assert_eq!(m.pad_for("a"), Some(PadId(0)));
        assert_eq!(m.pad_for("z"), Some(PadId(4)), "the pad that lost `a` takes `z`");
        assert_eq!(m.len(), 8);
        assert_eq!(m.bind_swapping("space", PadId(0)), Err(BindError::Reserved("space".into())));
    }

    #[test]
    fn swapping_with_an_unbound_pad_just_binds() {
        let mut m = HotkeyMap::new();
        assert_eq!(m.bind_swapping("q", PadId(3)), Ok(()));
        assert_eq!(m.pad_for("q"), Some(PadId(3)));
        m.unbind(PadId(3));
        assert!(m.is_empty());
    }

    #[test]
    fn replacing_the_map_releases_held_pads() {
        let mut t = tracker();
        down(&mut t, "a");
        let mut out = Vec::new();
        t.set_map(HotkeyMap::default_qwerty(8), &mut out);
        assert_eq!(out, vec![PadEvent::Release(PadId(4))]);
    }

    #[test]
    fn the_suppressed_list_is_bounded() {
        let mut t = HotkeyTracker::new(HotkeyMap::default_qwerty(32));
        for round in 0..3 {
            let keys = ["z", "x", "c", "v", "a", "s", "d", "f", "q", "w", "e", "r", "1", "2", "3", "4", "m", ","];
            for k in keys {
                down(&mut t, k);
            }
            mods(&mut t, if round % 2 == 0 { SHIFT } else { Modifiers::NONE });
        }
        assert!(t.suppressed.len() <= MAX_SUPPRESSED);
    }
}
