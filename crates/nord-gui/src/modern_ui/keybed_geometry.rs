//! Horizontal key geometry of the footer keybed, shared by the keys and the zone rail above them
//! so that a split boundary sits where its key is drawn.
//!
//! The keybed shows the instrument's 88 keys (A0..C8). A window too narrow for them shows fewer,
//! and octave steps move the view over the whole MIDI range.

/// White keys in MIDI `0..=127`.
const WHITES_TOTAL: usize = 75;
/// Index of A0 among the white keys of the MIDI range.
const A0_WHITE: usize = 12;
/// White keys from A0 to C8.
const WHITES_88: usize = 52;
/// White keys below C4.
const C4_WHITE: usize = 35;
/// Narrowest white key before the view shows fewer keys. ASSUMED: the black keys are then 11 pt,
/// still easy to hit with a mouse; 88 keys still fit the plugin's default 1280 window.
pub(super) const MIN_WHITE_W: f32 = 18.0;
/// ASSUMED: black key width as a part of the white key pitch.
const BLACK_WIDTH: f32 = 0.60;

/// The `index`th white key of the MIDI range.
fn white_note(index: usize) -> u8 {
    (index / 7 * 12) as u8 + [0, 2, 4, 5, 7, 9, 11][index % 7]
}

/// Which keys are on screen: `whites` white keys from the `first`th of the MIDI range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct KeyView {
    first: usize,
    whites: usize,
}

impl KeyView {
    /// The view of a keybed `width` points wide, moved by `shift` octaves. Unmoved it is A0..C8,
    /// or as many keys as fit, centred on middle C.
    pub(super) fn fit(width: f32, shift: i8) -> Self {
        let whites = ((width / MIN_WHITE_W) as usize).clamp(7, WHITES_88);
        let moved = Self::home(whites) as i32 + 7 * i32::from(shift);
        let first = moved.clamp(0, (WHITES_TOTAL - whites) as i32) as usize;
        Self { first, whites }
    }

    /// The first white key of an unmoved view of `whites` keys.
    fn home(whites: usize) -> usize {
        C4_WHITE
            .saturating_sub(whites / 2)
            .clamp(A0_WHITE, A0_WHITE + WHITES_88 - whites)
    }

    /// The octave shift one step down (`-1`) or up (`1`) from what is on screen. A stored shift
    /// can be far past an end after the window grew, so the step starts from the view itself
    /// and always moves it.
    pub(super) fn stepped(self, step: i8) -> i8 {
        let off = self.first as i32 - Self::home(self.whites) as i32;
        let shift = if step < 0 {
            -(-off).div_euclid(7) - 1
        } else {
            off.div_euclid(7) + 1
        };
        shift as i8
    }

    /// Lowest key on screen.
    pub(super) fn low(self) -> u8 {
        white_note(self.first)
    }

    /// Highest key on screen.
    pub(super) fn high(self) -> u8 {
        white_note(self.first + self.whites - 1)
    }

    /// Whether an octave step down (`-1`) or up (`1`) shows other keys.
    pub(super) fn can_move(self, step: i8) -> bool {
        if step < 0 {
            self.first > 0
        } else {
            self.first + self.whites < WHITES_TOTAL
        }
    }
}

pub(super) fn is_black_note(midi: u8) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

/// Key positions of a keybed drawn from `left` over `width` points.
#[derive(Debug, Clone, Copy)]
pub(super) struct KeyGeometry {
    left: f32,
    width: f32,
    pub(super) view: KeyView,
}

impl KeyGeometry {
    pub(super) fn new(left: f32, width: f32, view: KeyView) -> Self {
        Self { left, width, view }
    }

    /// Pitch of the white keys.
    pub(super) fn white_w(self) -> f32 {
        self.width / self.view.whites as f32
    }

    pub(super) fn black_w(self) -> f32 {
        self.white_w() * BLACK_WIDTH
    }

    /// Left edge of the key of `note`. A note below the view is at its left edge, a note above
    /// it at its right edge.
    pub(super) fn key_left(self, note: u8) -> f32 {
        if note < self.view.low() {
            return self.left;
        }
        if note > self.view.high() {
            return self.left + self.width;
        }
        let whites_below = (self.view.low()..note)
            .filter(|&m| !is_black_note(m))
            .count();
        let edge = self.left + whites_below as f32 * self.white_w();
        if is_black_note(note) {
            edge - self.black_w() * 0.5
        } else {
            edge
        }
    }
}

/// C2..C6, the view the geometry tests of the keys and the rail measure.
#[cfg(test)]
pub(super) const C2_TO_C6: KeyView = KeyView {
    first: 21,
    whites: 29,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_left_edges_follow_the_white_key_grid() {
        // 29 white keys over 290 points: 10 per white key.
        let g = KeyGeometry::new(5.0, 290.0, C2_TO_C6);
        assert_eq!((g.view.low(), g.view.high()), (36, 84));
        assert_eq!(g.key_left(36), 5.0, "C2");
        assert_eq!(g.key_left(41), 35.0, "F2");
        assert_eq!(g.key_left(60), 145.0, "C4");
        assert_eq!(g.key_left(84), 285.0, "C6, the last key");
        assert_eq!(g.key_left(61), 152.0, "C#4 straddles the C4 / D4 edge");
        assert_eq!(g.key_left(21), 5.0, "below the keybed");
        assert_eq!(g.key_left(96), 295.0, "above the keybed");
    }

    #[test]
    fn a_wide_keybed_shows_the_88_keys() {
        let view = KeyView::fit(52.0 * MIN_WHITE_W, 0);
        assert_eq!((view.low(), view.high()), (21, 108), "A0..C8");
        assert_eq!(view, KeyView::fit(4000.0, 0));
        assert_eq!((view.low()..=view.high()).count(), 88);
    }

    #[test]
    fn a_narrow_keybed_shows_what_fits_around_middle_c() {
        let view = KeyView::fit(29.0 * MIN_WHITE_W, 0);
        assert!(view.low() < 60 && view.high() > 60, "{view:?}");
        assert!(view.high() - view.low() < 52, "{view:?}");
    }

    #[test]
    fn octave_steps_reach_both_ends_of_the_midi_range() {
        for width in [200.0, 400.0, 1200.0] {
            let low = KeyView::fit(width, -12);
            let high = KeyView::fit(width, 12);
            assert_eq!((low.low(), high.high()), (0, 127), "{width}");
            assert!(!low.can_move(-1) && low.can_move(1));
            assert!(!high.can_move(1) && high.can_move(-1));
        }
        let (home, up) = (KeyView::fit(1200.0, 0), KeyView::fit(1200.0, 1));
        assert_eq!(up.low(), home.low() + 12, "one octave");
    }

    #[test]
    fn every_width_keeps_the_keys_usable_and_an_arrow_step_always_moves() {
        for width in [
            200.0, 300.0, 440.0, 620.0, 800.0, 935.0, 936.0, 1230.0, 2400.0,
        ] {
            let view = KeyView::fit(width, 0);
            assert!(
                width / view.whites as f32 >= MIN_WHITE_W - 0.01,
                "{width}: {view:?}"
            );
            assert_eq!(view.whites == 52, width >= 936.0, "{width}: {view:?}");
        }
        // scrolled to the top of a narrow window, then widened: one click already moves
        for shift in [-12, -5, 0, 5, 12] {
            for width in [440.0, 800.0, 1230.0] {
                let view = KeyView::fit(width, shift);
                for step in [-1, 1] {
                    let next = KeyView::fit(width, view.stepped(step));
                    assert_eq!(next != view, view.can_move(step), "{width} {shift} {step}");
                }
            }
        }
    }
}
