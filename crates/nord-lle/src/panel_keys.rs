//! Panel buttons for the real ARM0: `PanelEvent::Key` on the key matrix, with every level held
//! long enough for the firmware's column scan to see it (bean `ns4-lle6`).
//!
//! The firmware opens screens from the release edge of the matrix as `nord-arm` models it
//! (`tools/arm_keys.py`, "Correction"), so hold and repeat gestures do not work yet.

use nord_arm::machine::panel::KeyMatrix;

/// `(firmware key event id, strobe, port, bit)` of the buttons whose id and matrix position are
/// both known. VERIFIED: ids = `tools/arm_events.py::KEY_IDS` (dispatcher hooks, research note
/// s16.7), positions = the key sweeps of `docs/research/arm-oled-render.md` s7 and s12.1.
/// `master_clock` and `transpose` are the plain keys that open those popups. The other keys of
/// the matrix have no id recorded and are not mapped.
/// Checked by `tests/fw_values_panel.rs`.
const KEYS: [(u8, u8, u8, u8); 7] = [
    (16, 0x01, 0, 0),  // master clock
    (17, 0x01, 0, 1),  // transpose
    (36, 0x02, 1, 4),  // shift
    (118, 0x08, 0, 6), // page
    (145, 0x10, 0, 1), // store
    (146, 0x10, 0, 2), // program 1
    (147, 0x10, 0, 3), // program 2
];
/// EMPIRICAL: ticks a level is held. The harness needs 40 to 60 of its ticks for the program
/// buttons and presses with 100 (`tools/arm_screens.py`, research note s7); ASSUMED to carry
/// over to engine ticks; it does for Transpose on v1.66 (`tests/panel_display_fw.rs`).
pub const MIN_HOLD_TICKS: u32 = 100;

/// Matrix position `(strobe, port, bit)` of the button with firmware id `id`.
pub fn position(id: u8) -> Option<(u8, u8, u8)> {
    KEYS.iter()
        .find(|k| k.0 == id)
        .map(|&(_, s, p, b)| (s, p, b))
}

#[derive(Clone, Copy, Debug)]
struct Key {
    down: bool,
    /// Ticks the present level has been held.
    age: u32,
    /// Level changes still to play.
    changes: u32,
}

/// Level changes waiting to be played, one state per mapped button (no allocation).
#[derive(Clone, Debug)]
pub struct PanelKeys {
    keys: [Key; KEYS.len()],
}

impl Default for PanelKeys {
    fn default() -> Self {
        let idle = Key {
            down: false,
            age: MIN_HOLD_TICKS,
            changes: 0,
        };
        Self {
            keys: [idle; KEYS.len()],
        }
    }
}

impl PanelKeys {
    /// Presses or releases button `id`; `false` for an unmapped id. A tap shorter than the hold
    /// time is stretched, not lost.
    pub fn set(&mut self, id: u8, pressed: bool) -> bool {
        let Some(i) = KEYS.iter().position(|k| k.0 == id) else {
            return false;
        };
        let k = &mut self.keys[i];
        let last = k.down ^ (k.changes % 2 == 1);
        if last != pressed {
            k.changes = k.changes.saturating_add(1);
        }
        true
    }

    /// One engine tick: plays the level changes that are due.
    pub fn advance(&mut self, matrix: &mut KeyMatrix) {
        for (k, &(_, s, p, b)) in self.keys.iter_mut().zip(&KEYS) {
            k.age = k.age.saturating_add(1);
            if k.changes == 0 || k.age < MIN_HOLD_TICKS {
                continue;
            }
            k.changes -= 1;
            k.down = !k.down;
            k.age = 0;
            if k.down {
                matrix.press(s, p, b);
            } else {
                matrix.release(s, p, b);
            }
        }
    }

    /// True while a change is waiting or a button is down.
    pub fn busy(&self) -> bool {
        self.keys.iter().any(|k| k.down || k.changes > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(k: &mut PanelKeys, m: &mut KeyMatrix, ticks: u32) {
        for _ in 0..ticks {
            k.advance(m);
        }
    }

    #[test]
    fn a_tap_is_held_for_the_scan_and_a_double_tap_stays_two_presses() {
        let (mut k, mut m) = (PanelKeys::default(), KeyMatrix::default());
        for pressed in [true, false, true, false] {
            assert!(k.set(145, pressed));
        }
        let mut edges = Vec::new();
        let mut was = false;
        for t in 0..5 * MIN_HOLD_TICKS {
            k.advance(&mut m);
            let down = m.held.contains(&(0x10, 0, 1));
            if down != was {
                edges.push((t, down));
                was = down;
            }
        }
        let h = MIN_HOLD_TICKS;
        assert_eq!(
            edges,
            [(0, true), (h, false), (2 * h, true), (3 * h, false)]
        );
        assert!(!k.busy());
    }

    #[test]
    fn a_held_button_stays_down_and_unmapped_ids_are_refused() {
        let (mut k, mut m) = (PanelKeys::default(), KeyMatrix::default());
        assert!(k.set(36, true) && k.set(36, true), "a repeat is no change");
        assert!(k.set(146, true));
        run(&mut k, &mut m, 3 * MIN_HOLD_TICKS);
        assert_eq!(m.held.len(), 2, "shift and program 1 together");
        assert!(k.busy());
        assert!(!k.set(21, true), "undo is not a matrix key");
        assert_eq!(position(118), Some((0x08, 0, 6)));
        assert_eq!(position(0), None);
    }
}
