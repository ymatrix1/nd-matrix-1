//! The de-emphasis of a `.npno` sound, opt-in `--firmware-piano-deemphasis`.
//!
//! Every factory piano file names one of three rows in header byte `0xB5`. The ARM keeps it in the
//! piano core (`[obj + 0x64]`) and, when the sound is selected, sends that row as section 0 of the
//! layer's filter on the sample DSP, whatever the timbre is: row 0 is unity, rows 1 and 2 are one
//! pole low-passes. The engine has no such stage, so the sounds of rows 1 and 2 play bright.
//! `docs/research/piano-deemphasis.md`.
//!
//! ASSUMED: that the sample DSP runs the row as `y = b0 x + a1 y1` (the word order of
//! `piano-timbre-gain.md` s7.2) at 43,402.34 Hz on the layer mix. No audio oracle.

use super::PianoLayer;
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

/// Float words `(b0, a1)` of rows 1 and 2; the other three words of each row are zero.
///
/// VERIFIED (`tools/arm_piano_deemphasis.py`): the words the ARM sends for section 0.
const ROWS: [(u32, u32); 2] = [(0x3EBA_CD9F, 0x3F22_9931), (0x3E86_CB53, 0x3F3C_9A56)];

/// The row of a sound moved to the host rate, with its state per channel.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Deemphasis {
    state: [[f32; 2]; 2],
}

/// `[b0, b1, a1]` of a row at `sample_rate`: the all-pass substitution of
/// `timbre_filter/biquad.rs` for one pole (DC and Nyquist gains kept).
fn retuned(row: (u32, u32), sample_rate: f32) -> [f32; 3] {
    let r = f64::from(sample_rate) / FIRMWARE_FRAME_RATE_HZ;
    let k = (1.0 - r) / (1.0 + r);
    let (b0, a1) = (
        f64::from(f32::from_bits(row.0)),
        f64::from(f32::from_bits(row.1)),
    );
    let d = 1.0 - a1 * k;
    [(b0 / d) as f32, (b0 * k / d) as f32, ((a1 - k) / d) as f32]
}

impl Deemphasis {
    pub(super) fn clear(&mut self) {
        self.state = Default::default();
    }

    fn process(&mut self, [b0, b1, a1]: [f32; 3], x: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|ch| {
            let [x1, y1] = self.state[ch];
            let mut y = b0 * x[ch] + b1 * x1 + a1 * y1;
            // decayed tails must not turn into denormals
            if y.abs() < 1e-20 {
                y = 0.0;
            }
            self.state[ch] = [x[ch], y];
            y
        })
    }
}

impl PianoLayer {
    /// The coefficients of the loaded sound's row at the host rate, `None` when the switch is off
    /// or the sound has row 0 or no level model.
    fn deemphasis_row(&self) -> Option<[f32; 3]> {
        if !self.firmware_deemphasis {
            return None;
        }
        let row = self
            .sound
            .as_ref()?
            .firmware_level
            .as_ref()?
            .deemphasis_row();
        let row = ROWS.get(usize::from(row).checked_sub(1)?)?;
        Some(retuned(*row, self.sample_rate))
    }

    /// Runs the sum of the sample voices through the sound's row.
    pub(super) fn deemphasize(&mut self, sum: [f32; 2]) -> [f32; 2] {
        match self.deemphasis_row() {
            Some(row) => self.deemphasis.process(row, sum),
            None => {
                self.deemphasis.clear();
                sum
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::npno_level::{test_image, NpnoLevel};
    use super::super::NpnoSound;
    use super::*;
    use std::sync::Arc;

    fn layer(row: u8, on: bool) -> PianoLayer {
        let mut image = test_image(60, &[(0, 0, 0)], 0);
        image[0xB5] = row;
        let mut sound = NpnoSound::new_synthetic("s", 60, &[0.2; 9_600], 48_000.0);
        sound.firmware_level = NpnoLevel::parse(&image).map(Arc::new);
        let mut piano = PianoLayer::new(48_000.0);
        piano.set_sound(Some(Arc::new(sound)));
        piano.firmware_deemphasis = on;
        piano
    }

    /// Gain of the retuned row at `hz`.
    fn gain([b0, b1, a1]: [f32; 3], hz: f64) -> f64 {
        let w = std::f64::consts::TAU * hz / 48_000.0;
        let (c, s) = (w.cos(), w.sin());
        let num = (f64::from(b0) + f64::from(b1) * c).hypot(f64::from(b1) * s);
        let den = (1.0 - f64::from(a1) * c).hypot(f64::from(a1) * s);
        num / den
    }

    #[test]
    fn the_rows_are_low_passes_with_unity_at_dc() {
        for (row, half) in [(ROWS[0], 3_200.0), (ROWS[1], 2_100.0)] {
            let c = retuned(row, 48_000.0);
            assert!((gain(c, 0.0) - 1.0).abs() < 1e-3);
            let corner = 20.0 * gain(c, half).log10();
            assert!((-4.0..-2.0).contains(&corner), "{corner} dB at {half}");
            assert!(gain(c, 16_000.0) < 0.3);
        }
        // Row 2 cuts more.
        assert!(
            gain(retuned(ROWS[1], 48_000.0), 5_000.0) < gain(retuned(ROWS[0], 48_000.0), 5_000.0)
        );
    }

    #[test]
    fn only_the_switch_on_a_sound_with_a_row_filters() {
        for (row, on, filtered) in [
            (1, true, true),
            (2, true, true),
            (0, true, false),
            (1, false, false),
            (3, true, false),
        ] {
            let mut piano = layer(row, on);
            assert_eq!(piano.deemphasis_row().is_some(), filtered, "{row} {on}");
            let out = piano.deemphasize([1.0, -1.0]);
            assert_eq!(out != [1.0, -1.0], filtered, "{row} {on}: {out:?}");
        }
    }

    #[test]
    fn a_note_is_darker_and_the_state_restarts() {
        let peak_step = |piano: &mut PianoLayer| {
            piano.note_on(60, 100);
            piano.render_frame()[0].abs()
        };
        let (mut plain, mut dark) = (layer(1, false), layer(1, true));
        // The first sample of a step through a low-pass is a fraction of the step.
        let (a, b) = (peak_step(&mut plain), peak_step(&mut dark));
        assert!(a > 0.0 && b < 0.6 * a, "{a} {b}");
        dark.cut_voices();
        assert!((0..480).all(|_| dark.render_frame() == [0.0; 2]));
    }

    /// VERIFIED: `(files with a row, piano layers, programs)` of the factory backup, counting a
    /// layer that is enabled or sounds in a scene. Returns early without the backup (D20).
    #[test]
    fn factory_program_census_of_the_rows() {
        let path = std::env::var_os("NS4_FACTORY_BACKUP")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../.reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
            });
        if !path.is_file() {
            nord_testskip::skip("factory bank not found (.reference/ or NS4_FACTORY_BACKUP)");
            return;
        }
        let archive = crate::cbin::Ns4BackupArchive::open(&path).unwrap();
        let mut file = std::fs::File::open(&path).unwrap();
        let names: Vec<String> = archive.entries().iter().map(|e| e.name.clone()).collect();
        let mut with_row = std::collections::BTreeSet::new();
        for name in names.iter().filter(|n| n.ends_with(".npno")) {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            if NpnoLevel::parse(&bytes).unwrap().deemphasis_row() != 0 {
                with_row.insert(name.clone());
            }
        }
        let (mut layers, mut programs) = (0, 0);
        for name in names.iter().filter(|n| n.ends_with(".ns4p")) {
            let bytes = archive.read_entry(&mut file, name).unwrap();
            let prog = crate::cbin::CbinFile::parse(&bytes)
                .unwrap()
                .decode_program()
                .unwrap();
            let refs = archive.resolve_program_sounds(&prog);
            let mask = prog.global.scene_1_mask | prog.global.scene_2_mask;
            let hits = [
                (&prog.piano.layer_a, &refs.piano_a, 2u8),
                (&prog.piano.layer_b, &refs.piano_b, 3),
            ]
            .into_iter()
            .filter(|(layer, sound, bit)| {
                (layer.enabled || mask & (1 << bit) != 0)
                    && sound
                        .as_ref()
                        .is_some_and(|s| with_row.contains(s.as_str()))
            })
            .count();
            layers += hits;
            programs += usize::from(hits > 0);
        }
        assert_eq!((with_row.len(), layers, programs), (31, 315, 280));
    }

    /// The five words `(b0, b1, a1, b2, a2)` of rows 1 and 2 at ARM `0xC02AE11C`. Returns early
    /// without the v1.66 update file.
    #[test]
    fn rows_equal_the_image() {
        let Some(code) = crate::fw_image_v166::code() else {
            return;
        };
        for (row, (b0, a1)) in ROWS.into_iter().enumerate() {
            let at = 0xC02A_E11C + 20 * row as u32;
            assert_eq!(
                code.words(at, 5),
                [b0, 0, a1, 0, 0x8000_0000],
                "row {}",
                row + 1
            );
        }
    }
}
