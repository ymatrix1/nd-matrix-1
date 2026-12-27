//! Horizontal key geometry of the footer keybed (C2..C6), shared by the keys and the zone rail
//! above them so that a split boundary sits where its key is drawn.

/// ASSUMED (our layout, not the instrument's 88 keys): first and last key of the on-screen keybed.
pub(super) const FIRST: u8 = 36; // C2
pub(super) const LAST: u8 = 84; // C6
/// White keys in [`FIRST`]..=[`LAST`].
const WHITES: usize = 29;
/// ASSUMED: black key width as a part of the white key pitch.
const BLACK_WIDTH: f32 = 0.60;

pub(super) fn is_black_note(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

/// Key positions of a keybed drawn from `left` over `width` points.
#[derive(Debug, Clone, Copy)]
pub(super) struct KeyGeometry {
    left: f32,
    width: f32,
}

impl KeyGeometry {
    pub(super) fn new(left: f32, width: f32) -> Self {
        Self { left, width }
    }

    /// Pitch of the white keys.
    pub(super) fn white_w(self) -> f32 {
        self.width / WHITES as f32
    }

    pub(super) fn black_w(self) -> f32 {
        self.white_w() * BLACK_WIDTH
    }

    /// Left edge of the key of `note`. A note below the keybed is at its left edge, a note above
    /// it at its right edge.
    pub(super) fn key_left(self, note: u8) -> f32 {
        if note < FIRST {
            return self.left;
        }
        if note > LAST {
            return self.left + self.width;
        }
        let whites_below = (FIRST..note).filter(|&m| !is_black_note(m)).count();
        let edge = self.left + whites_below as f32 * self.white_w();
        if is_black_note(note) {
            edge - self.black_w() * 0.5
        } else {
            edge
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_left_edges_follow_the_white_key_grid() {
        // 29 white keys over 290 points: 10 per white key.
        let g = KeyGeometry::new(5.0, 290.0);
        assert_eq!(g.key_left(36), 5.0, "C2");
        assert_eq!(g.key_left(41), 35.0, "F2");
        assert_eq!(g.key_left(60), 145.0, "C4");
        assert_eq!(g.key_left(84), 285.0, "C6, the last key");
        assert_eq!(g.key_left(61), 152.0, "C#4 straddles the C4 / D4 edge");
        assert_eq!(g.key_left(21), 5.0, "below the keybed");
        assert_eq!(g.key_left(96), 295.0, "above the keybed");
        assert_eq!(
            (FIRST..=LAST).filter(|&m| !is_black_note(m)).count(),
            WHITES
        );
    }
}
