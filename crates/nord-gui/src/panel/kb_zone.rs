//! KB ZONE position model shared by the Organ and Piano strips (manual p.18, p.23, p.39).
//!
//! A layer's zone assignment is a set of the four green zone LEDs. The panel steps through five
//! positions with Shift + OCTAVE: `0` all four zones (the engine default, so an untouched panel
//! sends nothing), then the single zones `1..=4`. ASSUMED: the manual describes the zone LEDs
//! (p.39) but not the stepping order of the buttons; stepping over single zones is the smallest
//! model that reaches every split region. A hardware check would confirm it.

/// The four LED states of an LED set (bit `u` = zone `u + 1`).
pub fn lits_of(mask: u8) -> [bool; 4] {
    std::array::from_fn(|i| mask & (1 << i) != 0)
}

/// What the zone LEDs show: with the keyboard split off there are no zones, so every LED is dark.
///
/// VERIFIED against the demo video: the KB ZONE LEDs of the Organ and Piano are dark on every
/// program without a split (A:13, A:38, A:77) and light the focused layer's zones on those with one
/// (A:14: zones 3-4, A:34: zones 1-2).
pub fn shown(lits: [bool; 4], split_on: bool) -> [bool; 4] {
    if split_on {
        lits
    } else {
        [false; 4]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mask_lights_its_zones_only_while_split_is_on() {
        let lits = lits_of(0b0101);
        assert_eq!(lits, [true, false, true, false]);
        assert_eq!(shown(lits, true), lits);
        assert_eq!(shown(lits, false), [false; 4]);
    }
}
