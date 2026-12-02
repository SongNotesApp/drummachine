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
