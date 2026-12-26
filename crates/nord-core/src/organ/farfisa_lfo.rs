//! The vibrato of the Farfisa generator `0x122A71`: its own LFO bends the phase steps of the
//! divider (`--farfisa-vibrato on`, opt-in; the default keeps our scanner model).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.1.8. Research:
//! `docs/research/organ-farfisa-vibrato.md`.
//!
//! VERIFIED: the rate and depth words per program type are what the ARM writes
//! (`tools/arm_farfisa_vibrato.py arm`, 8 of 8 cases); the LFO law is the bit-exact model of the
//! routine (`tools/organ_farfisa_ref.py`, checked against the SHARC oracle), here in `f64` and
//! within 2 units of its multiplier word (`multipliers_follow_the_model`).

use super::farfisa_wheels::DSP_FRAME_RATE;
use super::types::{OrganModel, ScannerMode, ToneWheelSource};
use super::OrganLayer;

/// LFO increment per DSP call: slow (5.0 Hz) and fast (5.8 Hz), bit 0 of the type.
const RATE_WORDS: [u32; 2] = [0x000F_1900, 0x0011_8300];
/// Peak pitch deviation as a q31 word: light (1.07%) and deep (2.16%), bit 1 of the type.
const DEPTH_WORDS: [u32; 2] = [0x0160_0900, 0x02C3_DB00];
/// Odd polynomial of the LFO shape (triangle to near sine), the image words `DM 0xC27DA..DF`.
const COEF: [u32; 3] = [0x3FC9_0069, 0xBF24_5655, 0x3D92_AA8A];
/// Step multiplier without modulation: the image fine word, one half.
pub(super) const UNIT: i64 = 1 << 30;

/// Free running phase of the LFO, in units of 2^-32 cycle. It starts at 0 as in the image.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct FarfisaLfo {
    phase: f64,
}

impl FarfisaLfo {
    /// Advances by `calls` DSP calls (two frames each) with program type `kind` (0..=3) and
    /// returns the step multiplier word; `on` is the layer's vibrato enable.
    pub(super) fn advance(&mut self, calls: f64, kind: u8, on: bool) -> i64 {
        let kind = usize::from(kind.min(3));
        self.phase = (self.phase + f64::from(RATE_WORDS[kind & 1]) * calls) % 4_294_967_296.0;
        let depth = if on { DEPTH_WORDS[kind >> 1] } else { 0 };
        let x = f64::from(self.phase as u32 as i32) / 2_147_483_648.0;
        let tri = 2.0 * x.abs() - 1.0;
        let [a, b, c] = COEF.map(|w| f64::from(f32::from_bits(w)));
        let t2 = tri * tri;
        let shape = tri * (a + t2 * (b + t2 * c));
        let m = 1.0 + shape * f64::from(depth) / 2_147_483_648.0;
        (UNIT as f64 * m) as i64
    }
}

/// DSP calls per host sample at `sample_rate`.
pub(super) fn calls_per_sample(sample_rate: f32) -> f64 {
    DSP_FRAME_RATE / 2.0 / f64::from(sample_rate)
}

impl OrganLayer {
    /// Switches the Farfisa vibrato of the generator's LFO. It acts on a `Farfisa` layer with
    /// `ToneWheelSource::FarfisaWheels` and replaces the scanner model there.
    pub fn set_farfisa_vibrato(&mut self, on: bool) {
        if self.farfisa_vibrato != on {
            self.farfisa_vibrato = on;
            // drop the modulated steps at the next sample
            self.farfisa_synced = (0.0, f32::NAN);
            if let Some(k) = self.farfisa_keys.as_mut() {
                k.stop_vibrato();
            }
        }
    }

    /// Whether the switch of [`Self::set_farfisa_vibrato`] is on.
    pub fn farfisa_vibrato_on(&self) -> bool {
        self.farfisa_vibrato
    }

    /// `(program type, vibrato on)` while the LFO drives this layer.
    pub(super) fn farfisa_lfo_setting(&self) -> Option<(u8, bool)> {
        let drives = self.farfisa_vibrato
            && self.model == OrganModel::Farfisa
            && self.effective_tone_source() == ToneWheelSource::FarfisaWheels;
        drives.then(|| {
            (
                self.farfisa_vibrato_type,
                self.scanner_mode != ScannerMode::Off,
            )
        })
    }

    /// Advances the LFO of the host rate divider by one sample.
    pub(super) fn modulate_farfisa_wheels(&mut self) {
        if let Some((kind, on)) = self.farfisa_lfo_setting() {
            let k = self
                .farfisa_lfo
                .advance(calls_per_sample(self.sample_rate), kind, on);
            self.farfisa_wheels.set_multiplier(k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Multiplier words of `tools/arm_farfisa_vibrato.py golden` (the bit-exact model).
    #[test]
    fn multipliers_follow_the_model() {
        const CALLS: [u32; 6] = [1, 500, 1_000, 2_000, 3_000, 4_500];
        const WANT: [[i64; 6]; 4] = [
            [
                0x3f4f_fbca,
                0x3f7c_1754,
                0x3fea_5a7f,
                0x40aa_aebc,
                0x403f_a2d8,
                0x3f54_a4ed,
            ],
            [
                0x3f4f_fbd2,
                0x3f8a_7029,
                0x4012_fcfe,
                0x40ab_e85d,
                0x3fc7_ea36,
                0x3fcc_2f80,
            ],
            [
                0x3e9e_1314,
                0x3ef6_c391,
                0x3fd4_7968,
                0x4157_3347,
                0x407f_f4d8,
                0x3ea7_722f,
            ],
            [
                0x3e9e_1324,
                0x3f13_9cba,
                0x4026_2e40,
                0x4159_a9ea,
                0x3f8f_3a0b,
                0x3f97_d060,
            ],
        ];
        for (kind, want) in WANT.iter().enumerate() {
            let mut lfo = FarfisaLfo::default();
            let mut at = 0;
            for n in 1..=CALLS[5] {
                let k = lfo.advance(1.0, kind as u8, true);
                if n == CALLS[at] {
                    assert!((k - want[at]).abs() <= 2, "type {kind} call {n}: {k:#x}");
                    at = (at + 1).min(5);
                }
            }
        }
    }

    #[test]
    fn a_layer_without_vibrato_keeps_the_unit_multiplier_and_the_phase_runs() {
        let mut lfo = FarfisaLfo::default();
        assert_eq!(lfo.advance(1.0, 3, false), UNIT);
        assert_eq!(lfo.phase, f64::from(RATE_WORDS[1]));
        assert_ne!(lfo.advance(1.0, 3, true), UNIT);
    }

    #[test]
    fn the_rates_are_five_and_five_point_eight_hertz() {
        let hz = |w: u32| f64::from(w) / 4_294_967_296.0 * DSP_FRAME_RATE / 2.0;
        assert!((hz(RATE_WORDS[0]) - 5.0).abs() < 0.01);
        assert!((hz(RATE_WORDS[1]) - 5.8).abs() < 0.01);
    }

    #[test]
    fn the_layer_takes_the_lfo_on_a_farfisa_divider_only() {
        let mut o = OrganLayer::new(48_000.0);
        o.set_farfisa_vibrato(true);
        assert_eq!(o.farfisa_lfo_setting(), None, "a B3 layer");
        o.model = OrganModel::Farfisa;
        assert_eq!(o.farfisa_lfo_setting(), None, "the legacy source");
        o.tonewheel_source = ToneWheelSource::FarfisaWheels;
        o.scanner_mode = ScannerMode::Off;
        o.farfisa_vibrato_type = 2;
        assert_eq!(o.farfisa_lfo_setting(), Some((2, false)));
        o.scanner_mode = ScannerMode::C3;
        assert_eq!(o.farfisa_lfo_setting(), Some((2, true)));
        o.set_farfisa_vibrato(false);
        assert_eq!(o.farfisa_lfo_setting(), None);
    }

    #[test]
    fn the_divider_bends_and_returns() {
        let render = |vibrato: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.model = OrganModel::Farfisa;
            o.tonewheel_source = ToneWheelSource::FarfisaWheels;
            o.scanner_mode = ScannerMode::C3;
            o.farfisa_vibrato_type = 3;
            o.set_farfisa_vibrato(vibrato);
            (0..8_000)
                .map(|_| o.render_tonewheels(1.0 / 48_000.0)[45])
                .collect::<Vec<f32>>()
        };
        assert_ne!(render(true), render(false));
        let mut o = OrganLayer::new(48_000.0);
        o.model = OrganModel::Farfisa;
        o.tonewheel_source = ToneWheelSource::FarfisaWheels;
        o.set_farfisa_vibrato(true);
        o.scanner_mode = ScannerMode::Off;
        let plain: Vec<f32> = (0..8_000)
            .map(|_| o.render_tonewheels(1.0 / 48_000.0)[45])
            .collect();
        assert_eq!(plain, render(false), "vibrato off leaves the pitch alone");
    }
}
