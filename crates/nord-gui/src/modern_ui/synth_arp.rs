//! Arpeggiator / Gate values of one Synth layer beyond Run, KB Sync, Mst Clk and the octaves
//! (manual p.35-36), and the LFO's clock division (p.34).

use nord_core::cbin::SynthLayerDecoded;

/// The ten Master Clock divisions in engine index order (`ClockDivision::from_index`).
pub(super) const DIVISIONS: [&str; 10] = [
    "1/2", "1/2T", "1/4", "1/4T", "1/8", "1/8T", "1/16", "1/16T", "1/32", "1/32T",
];

/// Values of one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthArp {
    /// Direction `0..=3`: Up, Down, Up/Down, Random. Arp and Poly walk it.
    pub direction: u8,
    pub zigzag: bool,
    pub rate_bpm: f32,
    /// Index into [`DIVISIONS`] while synced to the Master Clock.
    pub division: u8,
    /// Thirds of an octave on top of the whole octaves, `0..=2`.
    pub range_extra: u8,
    /// Gate mode envelope hardness `0..=1`.
    pub gate_env: f32,
    pub pattern_on: bool,
    /// KB HOLD skips this layer.
    pub hold_exclude: bool,
    /// LFO division picked here; `None` keeps the program's own.
    pub lfo_division: Option<u8>,
}

impl Default for SynthArp {
    /// The engine's values of an untouched layer (`SynthLayer::new`).
    fn default() -> Self {
        Self {
            direction: 0,
            zigzag: false,
            rate_bpm: 120.0,
            division: 4,
            range_extra: 0,
            gate_env: 0.5,
            pattern_on: false,
            hold_exclude: false,
            lfo_division: None,
        }
    }
}

impl SynthArp {
    /// The values a loaded program stores for one layer. KB HOLD exclusion is a program-wide
    /// field, set by the program mirror.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        let thirds = l.arp.range_thirds();
        Self {
            direction: l.arp.direction.min(3),
            zigzag: l.arp.zigzag,
            rate_bpm: l.arp_bpm,
            // The engine's projection of the stored Rate on its nine grids
            // (`synth_params_arp.rs`, EMPIRICAL there).
            division: (9 * l.packed_arp_rate() / 128) as u8,
            range_extra: if thirds >= 9 { 0 } else { thirds % 3 },
            gate_env: l.arp.gate_env(),
            pattern_on: l.pattern.enabled,
            hold_exclude: false,
            lfo_division: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::synth::{ClockDivision, SynthLayer};

    #[test]
    fn the_default_is_the_untouched_engine_layer() {
        let l = SynthLayer::new(48_000.0);
        let d = SynthArp::default();
        assert_eq!(d.direction, l.arp_direction);
        assert_eq!(d.rate_bpm, l.arp_rate_bpm);
        assert_eq!(d.gate_env, l.perf.gate_env);
        assert_eq!(d.pattern_on, l.perf.pattern_on);
        assert_eq!(d.zigzag, l.perf.zigzag);
        let division = ClockDivision::from_index(i32::from(d.division));
        assert_eq!(division, l.perf.arp_division);
    }

    #[test]
    fn a_program_shows_its_arpeggiator_settings() {
        let mut l = SynthLayerDecoded {
            arp_bpm: 90.0,
            arp_rate_raw: 127,
            ..Default::default()
        };
        l.arp.direction = 2;
        l.arp.zigzag = true;
        l.arp.range = 127;
        l.pattern.enabled = true;
        let a = SynthArp::from_decoded(&l);
        assert_eq!((a.direction, a.zigzag, a.pattern_on), (2, true, true));
        assert_eq!((a.rate_bpm, a.range_extra, a.gate_env), (90.0, 0, 1.0));
    }
}
