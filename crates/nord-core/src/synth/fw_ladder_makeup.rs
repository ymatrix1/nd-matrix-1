//! Output gain of the Ladder24 stage against resonance (part of the opt-in `--synth-filter-drive`,
//! `docs/research/synth-ladder-makeup.md`).
//!
//! The stage `0x12549D` writes a gain to `DM(0xC2954)` (store at pc `0x125556`), read from a 129
//! word table at `DM(0xB0E11)` indexed by the resonance position. The drive stage multiplies it
//! into its output, after the saturator. The other filter types hold the word at 1.0. The table is
//! firmware data and is not copied (D128); this is a fit of it.

/// `(first index, coefficients)`: `gain = c0 + c1 u + c2 u^2 + c3 u^3 + c4 u^4` with
/// `u = (index - first) / 32`, the piece running to the next first index.
///
/// EMPIRICAL: least squares per piece against the 129 table words read from the running emulation,
/// max error 0.0018 (measured once; the test below checks 13 of them).
const PIECES: [(f32, [f32; 5]); 5] = [
    (0.0, [1.001185, 0.639263, 0.051277, -0.377541, 0.150004]),
    (49.0, [1.570_12, 0.175201, 1.346237, -1.133187, 0.0]),
    (75.0, [1.993_91, 0.041927, -0.500_29, 0.166072, 0.0]),
    (101.0, [1.786338, -0.334235, -3.552244, 5.268809, 0.0]),
    (113.0, [1.437641, -0.586833, 0.149659, 0.602592, 0.0]),
];

/// The gain at the layer's resonance (`0..=1`, the chip's position is `128 knob / 127`).
pub fn fw_ladder_makeup(resonance: f32) -> f32 {
    let pos = if resonance.is_finite() {
        (resonance * 128.0).clamp(0.0, 127.999)
    } else {
        0.0
    };
    let (first, c) = PIECES
        .iter()
        .rev()
        .find(|(first, _)| pos >= *first)
        .copied()
        .unwrap_or(PIECES[0]);
    let u = (pos - first) / 32.0;
    c[0] + u * (c[1] + u * (c[2] + u * (c[3] + u * c[4])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_sampled_table_points() {
        for (index, want) in [
            (0.0_f32, 1.0_f32),
            (8.0, 1.159195),
            (16.0, 1.295103),
            (32.0, 1.46388),
            (40.0, 1.509073),
            (49.0, 1.568702),
            (64.0, 1.831293),
            (75.0, 1.993117),
            (88.0, 1.93944),
            (101.0, 1.786657),
            (113.0, 1.43942),
            (120.0, 1.323262),
        ] {
            let got = fw_ladder_makeup(index / 128.0);
            assert!((got - want).abs() < 0.002, "{index}: {got}");
        }
        assert!((fw_ladder_makeup(1.0) - 1.258925).abs() < 0.002);
        assert_eq!(fw_ladder_makeup(f32::NAN), fw_ladder_makeup(0.0));
        assert_eq!(fw_ladder_makeup(9.0), fw_ladder_makeup(1.0));
    }

    #[test]
    fn a_driven_ladder_layer_takes_the_gain_of_its_resonance() {
        use crate::synth::{SynthChain, SynthLayer};
        use crate::synth_types::FilterModel;
        // A soft key keeps the saturator linear, so the switch changes the level by the stage's
        // small-signal gain times the makeup.
        let step = |model, resonance: f32| {
            let rms = |on: bool| {
                let mut s = SynthLayer::new(48_000.0);
                s.chain = SynthChain::FirmwareStrip;
                s.filter_model = model;
                s.resonance = resonance;
                s.filter_drive = 0.0;
                s.fw_filter_drive = on;
                s.fw_osc_pre_filter = true;
                s.amp_velocity = 1.0;
                s.note_on(36, 1);
                let y: Vec<f32> = (0..9_600).map(|_| s.render_frame()[0]).collect();
                (y.iter().map(|v| v * v).sum::<f32>() / y.len() as f32).sqrt()
            };
            rms(true) / rms(false)
        };
        let ladder = step(FilterModel::Ladder24, 0.5) / step(FilterModel::Ladder24, 0.0);
        assert!(
            (ladder / fw_ladder_makeup(0.5) - 1.0).abs() < 0.03,
            "{ladder}"
        );
        let lp = step(FilterModel::Lp24, 0.5) / step(FilterModel::Lp24, 0.0);
        assert!((lp - 1.0).abs() < 1e-3, "{lp}");
    }
}
