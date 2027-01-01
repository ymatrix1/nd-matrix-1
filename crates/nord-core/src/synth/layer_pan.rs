//! Synth layer pan (`kLayerPanSyn`, -60..60), on by default (`--legacy-synth-layer-pan`)
//! (`docs/research/synth-layer-pan.md`).

use super::SynthLayer;

/// Ends of the firmware pan range. VERIFIED: the range of `Edt_SynCom_kLayerPanSynA..C`
/// (`docs/research/arm-edit-params.csv`). Check: `the_pan_range_is_that_of_the_edit_table`.
pub const LAYER_PAN_MAX: i8 = 60;

/// The pan position of the stored 7-bit field: two's complement, held to the panel range.
///
/// VERIFIED (run): raw 4 / 32 / 96 / 124 move the LLE output by +4 / +32 / -32 / -4 steps of the
/// gain table (`docs/research/synth-layer-pan.md`). Values beyond +-60 are not written by the
/// instrument (ASSUMED: held to the range).
/// Checks: `the_stored_field_is_signed` (field to position) and
/// `the_gains_equal_the_captured_arm_words` (position to gain); the LLE output itself is rerun by
/// `tools/synth_layer_pan_probe.py`.
pub fn layer_pan_position(raw: u8) -> i8 {
    let signed = if raw & 0x40 != 0 {
        i16::from(raw & 0x7F) - 128
    } else {
        i16::from(raw & 0x7F)
    };
    let max = i16::from(LAYER_PAN_MAX);
    signed.clamp(-max, max) as i8
}

/// The 7-bit field of a pan position: the inverse of [`layer_pan_position`].
pub fn layer_pan_raw(position: i8) -> u8 {
    position.clamp(-LAYER_PAN_MAX, LAYER_PAN_MAX) as u8 & 0x7F
}

/// Left and right gain of a pan position (positive is to the right).
///
/// VERIFIED: `(1 - x)(1 + x / 3)` and `(1 + x)(1 - x / 3)` with `x = position / 60` give the two
/// ARM gain words `DM(0xC1390 / 0xC1391)` at every position
/// (`tools/arm_edit_knobs.py`, `kLayerPanSynA`; test `the_gains_equal_the_captured_arm_words`).
#[inline]
pub fn layer_pan_gains(position: i8) -> (f32, f32) {
    let x = f32::from(position) / f32::from(LAYER_PAN_MAX);
    ((1.0 - x) * (1.0 + x / 3.0), (1.0 + x) * (1.0 - x / 3.0))
}

impl SynthLayer {
    /// One stereo frame of the layer, panned under `layer_pan_law`.
    ///
    /// VERIFIED: the gains act ahead of the layer effects: all three synth voice cores put
    /// panned words into the FX chip (LLE, `tools/synth_layer_pan_place.py`, hard right leaves the
    /// left words under 1e-6). The port scales the layer's voice sum, the same for a linear gain.
    pub fn render_frame(&mut self) -> [f32; 2] {
        let [l, r] = self.render_voices();
        if !self.layer_pan_law || self.layer_pan == 0 {
            return [l, r];
        }
        let (gl, gr) = layer_pan_gains(self.layer_pan);
        [l * gl, r * gr]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stored_field_is_signed() {
        assert_eq!(layer_pan_position(0), 0);
        assert_eq!(layer_pan_position(4), 4);
        assert_eq!(layer_pan_position(124), -4);
        assert_eq!(layer_pan_position(68), -60);
        assert_eq!(layer_pan_position(60), 60);
        assert_eq!(layer_pan_position(64), -60, "held to the range");
    }

    #[test]
    fn the_raw_field_round_trips_every_position() {
        for p in -LAYER_PAN_MAX..=LAYER_PAN_MAX {
            assert_eq!(layer_pan_position(layer_pan_raw(p)), p);
        }
    }

    #[test]
    fn a_decoded_layer_reaches_the_engine_and_a_default_one_is_centred() {
        use crate::cbin::synth_preset::SynthLayerDecoded;
        let apply = |dec: &SynthLayerDecoded| {
            let mut s = SynthLayer::new(48_000.0);
            let mut cutoff = crate::morph::MorphParameter::new(0.0);
            crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff, dec);
            s.layer_pan
        };
        assert_eq!(apply(&SynthLayerDecoded::default()), 0);
        let panned = SynthLayerDecoded {
            pan: 68.0 / 127.0,
            ..SynthLayerDecoded::default()
        };
        assert_eq!(apply(&panned), -60);
    }

    #[test]
    fn the_gains_equal_the_captured_arm_words() {
        use super::super::tests_capture_digest::digest;
        // The ARM words are the f64 laws rounded once, at every position but 0 (not captured).
        let positions = || (-LAYER_PAN_MAX..=LAYER_PAN_MAX).filter(|p| *p != 0);
        let arm = |p: i8, lane: usize| {
            let x = f64::from(p) / f64::from(LAYER_PAN_MAX);
            let gains = [(1.0 - x) * (1.0 + x / 3.0), (1.0 + x) * (1.0 - x / 3.0)];
            gains[lane] as f32
        };
        let words = (0..2).flat_map(|lane| positions().map(move |p| arm(p, lane).to_bits()));
        assert_eq!(digest(words), 0x1984_29B8_1055_822D);
        for p in positions() {
            let (l, r) = layer_pan_gains(p);
            assert!(
                (l - arm(p, 0)).abs() < 1e-5 && (r - arm(p, 1)).abs() < 1e-5,
                "{p}"
            );
        }
    }

    #[test]
    fn a_new_layer_hears_the_pan_and_a_legacy_layer_does_not() {
        assert!(SynthLayer::new(48_000.0).layer_pan_law);
        assert!(!SynthLayer::legacy(48_000.0).layer_pan_law);
    }

    #[test]
    fn the_pan_acts_only_with_the_flag() {
        let render = |law, position| {
            let mut s = SynthLayer::new(48_000.0);
            s.layer_pan_law = law;
            s.layer_pan = position;
            s.note_on(60, 100);
            (0..4_800).map(|_| s.render_frame()).collect::<Vec<_>>()
        };
        let centre = render(false, 0);
        assert_eq!(render(false, 60), centre);
        assert_eq!(render(true, 0), centre);
        assert!(render(true, 60).iter().all(|f| f[0] == 0.0));
        assert!(render(true, -60).iter().all(|f| f[1] == 0.0));
        assert!(render(true, 60).iter().any(|f| f[1] != 0.0));
    }

    #[test]
    fn the_pan_range_is_that_of_the_edit_table() {
        let csv = include_str!("../../../../docs/research/arm-edit-params.csv");
        for name in ["SynA", "SynB", "SynC"].map(|l| format!("Edt_SynCom_kLayerPan{l}")) {
            let row = csv.lines().find(|r| r.split(',').nth(3) == Some(&name));
            let mut range = row.expect("row").split(',').skip(4);
            let max = i32::from(LAYER_PAN_MAX);
            assert_eq!(range.next().unwrap().parse::<i32>(), Ok(-max), "{name}");
            assert_eq!(range.next().unwrap().parse::<i32>(), Ok(max), "{name}");
        }
    }

    #[test]
    fn the_range_is_the_firmware_edit_range() {
        const PARAMS: &str = include_str!("../../../../docs/research/arm-edit-params.csv");
        for name in ["A", "B", "C"] {
            let name = format!(",Edt_SynCom_kLayerPanSyn{name},");
            let row = PARAMS.lines().find(|l| l.contains(&name)).unwrap();
            let cell = |k: usize| row.split(',').nth(k).unwrap().parse::<i8>().unwrap();
            assert_eq!(
                (cell(4), cell(5)),
                (-LAYER_PAN_MAX, LAYER_PAN_MAX),
                "{name}"
            );
        }
    }
}
