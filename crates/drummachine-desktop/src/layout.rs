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
    fn every_pad_has_a_cell() {
        for n in 1..=64 {
            let (c, r) = grid(n);
            assert!(c * r >= n, "{n} pads in {c} by {r}");
        }
    }
}
