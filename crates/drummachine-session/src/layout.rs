//! How many columns and rows the pad grid has.

/// Columns and rows for `pads` pads: up to four in one row of that many (two by two for four), 8 as 4 by 2, 16 as 4 by 4, and more than
/// 16 in rows of 8.
pub fn grid(pads: usize) -> (usize, usize) {
    let cols = match pads {
        0 => 1,
        1..=3 => pads,
        4 => 2,
        5..=16 => 4,
        _ => 8,
    };
    (cols, pads.div_ceil(cols).max(1))
}

/// The row (from the top) and column of pad `i` in a grid `cols` wide with `rows` rows. Pad 1 is the bottom left, like the keys under the
/// hands, so the first row of pads is the bottom row of the grid.
pub fn cell(i: usize, cols: usize, rows: usize) -> (usize, usize) {
    (rows - 1 - (i / cols).min(rows - 1), i % cols)
}

/// One loop-strip row: 19 px (the label line and the 14 px cells centred in it) and the 2 px gap under it.
pub const STRIP_ROW_PITCH: f32 = 21.0;

/// The smallest and largest height the user can drag the loop strip rows to.
pub const STRIP_MIN: f32 = 32.0;
pub const STRIP_MAX: f32 = 640.0;

/// The loop strip height that shows every one of `pads` rows (up to 400 px; past that the rows scroll).
pub fn default_strip_height(pads: usize) -> f32 {
    (pads as f32 * STRIP_ROW_PITCH - 2.0).clamp(STRIP_MIN, 400.0)
}

/// `h` kept inside the allowed range; a NaN is the minimum.
pub fn clamp_strip_height(h: f32) -> f32 {
    if h.is_nan() { STRIP_MIN } else { h.clamp(STRIP_MIN, STRIP_MAX) }
}

/// The default, smallest and largest height of the arrangement lane (the same kind of drag as the loop strip).
pub const DEFAULT_ARRANGEMENT_HEIGHT: f32 = 34.0;
pub const ARRANGEMENT_MIN: f32 = 28.0;
pub const ARRANGEMENT_MAX: f32 = 640.0;

pub fn clamp_arrangement_height(h: f32) -> f32 {
    if h.is_nan() { ARRANGEMENT_MIN } else { h.clamp(ARRANGEMENT_MIN, ARRANGEMENT_MAX) }
}

/// The loop-strip pad label column: default, smallest and largest width.
pub const DEFAULT_LABEL_WIDTH: f32 = 84.0;
pub const LABEL_WIDTH_MIN: f32 = 48.0;
pub const LABEL_WIDTH_MAX: f32 = 280.0;

pub fn clamp_label_width(w: f32) -> f32 {
    if w.is_nan() { LABEL_WIDTH_MIN } else { w.clamp(LABEL_WIDTH_MIN, LABEL_WIDTH_MAX) }
}

/// The beat ruler labels: a bar number on the first beat of each bar of four, nothing on the others.
pub fn beat_labels(beats: u32) -> Vec<Option<String>> {
    (0..beats).map(|b| (b % BEATS_PER_BAR == 0).then(|| (b / BEATS_PER_BAR + 1).to_string())).collect()
}

/// The beats in a bar the ruler draws.
pub const BEATS_PER_BAR: u32 = 4;

/// The bar (from 0) a position in beats falls in.
pub fn bar_of_beat(beat: f64) -> u32 {
    (beat.max(0.0) / f64::from(BEATS_PER_BAR)).floor() as u32
}

/// How far a lane zooms out and in (1 is the default).
pub const ZOOM_RANGE: (f32, f32) = (0.5, 8.0);

/// How far the arrangement zooms out and in: in to 64 times, where a 1/64 step is a whole bar's width over 64, 48 px on the
/// desktop's 48 px bar (and about 44 px on the phone's), wide enough to click and drag.
pub const ARRANGEMENT_ZOOM_RANGE: (f32, f32) = (0.5, 64.0);

/// The range a lane zooms within: the arrangement's (`timeline` false) or the timeline's.
pub fn zoom_range(timeline: bool) -> (f32, f32) {
    if timeline { ZOOM_RANGE } else { ARRANGEMENT_ZOOM_RANGE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_sizes() {
        assert_eq!(grid(8), (4, 2));
        assert_eq!(grid(16), (4, 4));
        assert_eq!(grid(4), (2, 2));
        assert_eq!(grid(32), (8, 4));
        assert_eq!(grid(1), (1, 1));
        assert_eq!(grid(0), (1, 1));
        assert_eq!(grid(5), (4, 2));
        assert_eq!(grid(64), (8, 8));
    }

    #[test]
    fn the_strip_height_fits_every_row_by_default_and_stays_in_range() {
        assert_eq!(default_strip_height(8), 166.0);
        assert_eq!(default_strip_height(1), STRIP_MIN);
        assert_eq!(default_strip_height(64), 400.0);
        assert_eq!(
            (clamp_strip_height(1.0), clamp_strip_height(100.0), clamp_strip_height(9e9), clamp_strip_height(f32::NAN)),
            (STRIP_MIN, 100.0, STRIP_MAX, STRIP_MIN)
        );
    }

    #[test]
    fn pad_one_is_the_bottom_left() {
        assert_eq!(cell(0, 4, 2), (1, 0));
        assert_eq!(cell(3, 4, 2), (1, 3));
        assert_eq!(cell(4, 4, 2), (0, 0));
        assert_eq!(cell(7, 4, 2), (0, 3));
    }

    #[test]
    fn the_ruler_numbers_each_bar() {
        let l = beat_labels(9);
        assert_eq!(l.iter().map(|x| x.as_deref()).collect::<Vec<_>>(), vec![Some("1"), None, None, None, Some("2"), None, None, None, Some("3")]);
        assert_eq!((bar_of_beat(0.0), bar_of_beat(3.99), bar_of_beat(4.0), bar_of_beat(-1.0)), (0, 0, 1, 0));
    }

    #[test]
    fn every_pad_has_a_cell() {
        for n in 1..=64 {
            let (c, r) = grid(n);
            assert!(c * r >= n, "{n} pads in {c} by {r}");
        }
    }
}
