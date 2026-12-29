//! Per-layer KB ZONE, Aux KB and focus state of the Modern UI strips (manual p.18, p.23, p.27-28, p.39).
//!
//! The hardware assigns the *focused* layer of a section to keyboard zones; the four zone LEDs show
//! that layer's set, and only once a split is on. Each layer keeps its own set, so the strips edit
//! the focused layer instead of always layer A.
//!
//! Layer order is the engine's `LayerId` order: Organ A, B, Piano A, B, Synth A, B, C.

use nord_core::engine::zone_code;

/// A section of the instrument with its own layer strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Organ,
    Piano,
    Synth,
}

impl Section {
    /// Section position (organ 0, piano 1, synth 2).
    const fn index(self) -> usize {
        match self {
            Section::Organ => 0,
            Section::Piano => 1,
            Section::Synth => 2,
        }
    }

    /// Number of layers of the section.
    pub const fn layers(self) -> usize {
        match self {
            Section::Organ | Section::Piano => 2,
            Section::Synth => 3,
        }
    }

    /// Index of the section's layer A in the 7-layer arrays.
    pub const fn first_layer(self) -> usize {
        match self {
            Section::Organ => 0,
            Section::Piano => 2,
            Section::Synth => 4,
        }
    }
}

/// Zone sets, Aux KB flags and focus of every layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerKb {
    /// Layer button pressed last since the program loaded (SOLO monitors it).
    last_press: Option<(Section, usize)>,
    /// Zone LED set per layer (bit `u` = zone `u + 1`), never empty.
    zones: [u8; 7],
    /// Aux KB flag per layer.
    aux: [bool; 7],
    /// Focused layer of each section (0 = A).
    focus: [usize; 3],
    /// Layer button pressed since the Effects bay last looked ([`Self::take_pressed`]).
    pressed: Option<(Section, usize)>,
}

impl Default for LayerKb {
    /// Every layer on all four zones: the engine default, so an untouched strip sends nothing.
    fn default() -> Self {
        Self {
            last_press: None,
            zones: [0b1111; 7],
            aux: [false; 7],
            focus: [0; 3],
            pressed: None,
        }
    }
}

/// The zone set after a click on zone button `z` (0-based) while `mask` is assigned.
///
/// Toggles the zone when the result is a set the firmware can store (`zone_code` finds a
/// `kKbZone` code for it). Otherwise the click selects that single zone. The last zone of a layer
/// cannot be switched off: a layer always keeps one zone (engine rule of `set_layer_zone_leds`).
pub fn toggle_zone(mask: u8, z: u8) -> u8 {
    let bit = 1u8 << (z & 3);
    let toggled = (mask ^ bit) & 0b1111;
    if toggled == 0 {
        mask & 0b1111
    } else if zone_code(toggled).is_some() {
        toggled
    } else {
        bit
    }
}

impl LayerKb {
    /// Zone LED sets of all seven layers, from a loaded program.
    pub fn load_zones(&mut self, leds: [u8; 7]) {
        for (z, l) in self.zones.iter_mut().zip(leds) {
            if l & 0b1111 != 0 {
                *z = l & 0b1111;
            }
        }
    }

    /// Aux KB flag of layer `slot` (`0..7`, Organ A/B, Piano A/B, Synth A/B/C), from the host.
    pub fn load_aux(&mut self, slot: usize, on: bool) {
        if let Some(flag) = self.aux.get_mut(slot) {
            *flag = on;
        }
    }

    /// Aux KB flag of layer `slot` (`0..7`).
    pub fn aux_of(&self, slot: usize) -> bool {
        self.aux.get(slot).copied().unwrap_or(false)
    }

    /// Zone LED set of layer `slot` (`0..7`).
    pub fn zones_of(&self, slot: usize) -> u8 {
        self.zones.get(slot).copied().unwrap_or(0)
    }

    /// Focused layer of `section` (0 = A).
    pub fn focus(&self, section: Section) -> usize {
        self.focus[section.index()].min(section.layers() - 1)
    }

    /// Gives `layer` of `section` the focus. Selecting never changes a layer's ON state: that is
    /// the power button under the layer letter (issue #969). Not a button press: program loads,
    /// Layer Scene switches and other focus changes use it.
    pub fn select_layer(&mut self, section: Section, layer: usize) {
        self.focus[section.index()] = layer.min(section.layers() - 1);
    }

    /// A press of a layer button: [`Self::select_layer`], the FX focus follows (manual p.48) and
    /// SOLO monitors the layer (p.15).
    pub fn press_layer(&mut self, section: Section, layer: usize) {
        self.select_layer(section, layer);
        let press = (section, self.focus(section));
        self.pressed = Some(press);
        self.last_press = Some(press);
    }

    /// The layer button pressed since the last call.
    pub fn take_pressed(&mut self) -> Option<(Section, usize)> {
        self.pressed.take()
    }

    /// Section and layer of the last [`Self::press_layer`] since the program loaded.
    pub fn last_press(&self) -> Option<(Section, usize)> {
        self.last_press
    }

    /// Forgets the last press (a loaded program).
    pub fn forget_press(&mut self) {
        self.last_press = None;
    }

    fn slot(&self, section: Section) -> usize {
        section.first_layer() + self.focus(section)
    }

    /// Zone set of the focused layer of `section`.
    pub fn zones(&self, section: Section) -> u8 {
        self.zones[self.slot(section)]
    }

    /// Sets the zone set of the focused layer of `section`; an empty set is ignored.
    pub fn set_zones(&mut self, section: Section, leds: u8) {
        if leds & 0b1111 != 0 {
            let i = self.slot(section);
            self.zones[i] = leds & 0b1111;
        }
    }

    /// Aux KB flag of the focused layer of `section`.
    pub fn aux(&self, section: Section) -> bool {
        self.aux[self.slot(section)]
    }

    /// Sets the Aux KB flag of the focused layer of `section`.
    pub fn set_aux(&mut self, section: Section, on: bool) {
        let i = self.slot(section);
        self.aux[i] = on;
    }

    /// Zones used by any layer of `section` (for the footer split rail).
    pub fn section_zones(&self, section: Section) -> u8 {
        let b = section.first_layer();
        self.zones[b..b + section.layers()]
            .iter()
            .fold(0, |acc, z| acc | z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_put_every_layer_on_all_zones_like_the_engine() {
        let kb = LayerKb::default();
        for s in [Section::Organ, Section::Piano, Section::Synth] {
            assert_eq!(kb.zones(s), 0b1111);
            assert_eq!(kb.focus(s), 0);
        }
    }

    #[test]
    fn zones_belong_to_the_focused_layer() {
        let mut kb = LayerKb::default();
        kb.select_layer(Section::Synth, 1);
        kb.set_zones(Section::Synth, 0b1100);
        assert_eq!(kb.zones(Section::Synth), 0b1100);
        kb.select_layer(Section::Synth, 0);
        assert_eq!(kb.zones(Section::Synth), 0b1111, "layer A is untouched");
        kb.select_layer(Section::Synth, 2);
        assert_eq!(kb.zones(Section::Synth), 0b1111, "layer C is untouched");
        assert_eq!(kb.section_zones(Section::Synth), 0b1111);
        kb.select_layer(Section::Synth, 1);
        assert_eq!(kb.zones(Section::Synth), 0b1100);
        assert_eq!(kb.zones(Section::Organ), 0b1111, "other sections too");
    }

    #[test]
    fn selecting_moves_the_focus_and_clamps_to_the_section() {
        let mut kb = LayerKb::default();
        kb.select_layer(Section::Piano, 1);
        assert_eq!(kb.focus(Section::Piano), 1);
        kb.select_layer(Section::Piano, 1);
        assert_eq!(kb.focus(Section::Piano), 1, "a second click keeps it");
        kb.select_layer(Section::Piano, 5);
        assert_eq!(kb.focus(Section::Piano), 1);
        kb.select_layer(Section::Piano, 0);
        assert_eq!(kb.focus(Section::Piano), 0);
    }

    #[test]
    fn aux_flag_is_per_layer() {
        let mut kb = LayerKb::default();
        kb.select_layer(Section::Organ, 1);
        kb.set_aux(Section::Organ, true);
        kb.select_layer(Section::Organ, 0);
        assert!(!kb.aux(Section::Organ));
        kb.select_layer(Section::Organ, 1);
        assert!(kb.aux(Section::Organ));
    }

    #[test]
    fn an_empty_zone_set_is_ignored() {
        let mut kb = LayerKb::default();
        kb.set_zones(Section::Piano, 0);
        assert_eq!(kb.zones(Section::Piano), 0b1111);
    }

    #[test]
    fn toggle_only_yields_sets_the_firmware_can_store() {
        assert_eq!(
            toggle_zone(0b1111, 0),
            0b1110,
            "drop zone 1: zones 2-4 (code exists)"
        );
        assert_eq!(toggle_zone(0b0011, 2), 0b0111, "extend 1-2 to 1-3");
        assert_eq!(
            toggle_zone(0b0001, 2),
            0b0100,
            "1 + 3 has no code: select zone 3 alone"
        );
        assert_eq!(
            toggle_zone(0b1111, 1),
            0b0010,
            "2 + 3 + 4 minus 2 is 1,3,4: no code"
        );
        assert_eq!(toggle_zone(0b0100, 2), 0b0100, "the last zone stays");
        for mask in 1u8..16 {
            for z in 0..4 {
                let r = toggle_zone(mask, z);
                assert!(
                    r != 0 && zone_code(r).is_some() || r == mask,
                    "{mask:04b} z{z}"
                );
            }
        }
    }
}
