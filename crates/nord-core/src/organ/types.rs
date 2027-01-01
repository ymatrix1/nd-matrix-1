//! Shared constants and enums of the organ engine.
//!
//! Spec: `docs/specs/organ-engine.md`

use serde::{Deserialize, Serialize};

/// Number of physical tonewheels in a Hammond B3 generator (`1..=91`).
pub const NUM_TONEWHEELS: usize = 91;

/// Maximum delay buffer capacity in samples for Hammond scanner vibrato (~10 ms at 192 kHz).
pub(super) const SCANNER_BUFFER_SIZE: usize = 2048;

/// Fixed stereo delay line capacity in samples for Model 122 Doppler & cabinet reflections (~10 ms at 48 kHz).
pub(super) const ROTARY_BUFFER_SIZE: usize = 1024;

/// Synchronous AC drive motor reference frequency (1200 RPM = 20 rev/sec).
pub(super) const HAMMOND_MOTOR_HZ: f32 = 20.0;

/// Authentic Hammond 12-tone drive/driven integer gear tooth ratios (`C` through `B`).
///
/// Top-octave tonewheels (`tw >= 84`) use physical 192-tooth wheels paired with a 4/3 step-up gear
/// (effective `256` pulses per motor-ratio cycle).
pub const HAMMOND_GEAR_RATIOS: [(u32, u32); 12] = [
    (85, 104),  // C
    (71, 82),   // C#
    (67, 73),   // D
    (105, 108), // D# (35/36)
    (103, 100), // E
    (84, 77),   // F (12/11)
    (74, 64),   // F# (37/32)
    (98, 80),   // G (49/40)
    (96, 74),   // G# (48/37)
    (88, 64),   // A (11/8 => 440.000 Hz at A4)
    (67, 46),   // A#
    (108, 70),  // B (54/35)
];

/// Rotary bass/horn crossover.
///
/// ASSUMED: 800 Hz is not confirmed as the firmware rotary crossover. The `800.0` literals at
/// `0xC00DB130` (ref `0xC00DB010`) and `0xC00E0098` (ref `0xC00DFF90`) in v1.66 `bank0_CODE.bin`
/// are table-index multipliers (`cmp r0, #0x12c` into the 300-byte `0..39` lookup table at
/// `0xC02B6020 + 0x4c`, alongside `450.0`, `500.0`, `600.0`), not a crossover filter
/// (`tools/verify_organ_rotary_vox.py`, `tests::the_crossover_and_balance_steps_are_the_arm_literals`).
pub const ROTARY_CROSSOVER_HZ: f32 = 800.0;

/// Rotary Bass/Horn balance menu steps (`70/30 .. 30/70`).
///
/// VERIFIED: the five menu names at `0xC02C20D8` of the v1.66 ARM code
/// (`tools/verify_organ_rotary_vox.py`,
/// `tests::the_crossover_and_balance_steps_are_the_arm_literals`).
pub const ROTARY_BASS_HORN_BALANCES: [(f32, f32); 5] = [
    (0.70, 0.30),
    (0.60, 0.40),
    (0.50, 0.50),
    (0.40, 0.60),
    (0.30, 0.70),
];

/// Supported Organ models in the Nord Stage 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrganModel {
    B3,
    Vox,
    Farfisa,
    Pipe1,
    Pipe2,
}

/// Hammond mechanical scanner vibrato and chorus modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ScannerMode {
    #[default]
    Off,
    V1,
    V2,
    V3,
    C1,
    C2,
    C3,
}

/// Rotary speaker speed state (`Slow` Chorale vs `Fast` Tremolo).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotarySpeed {
    Stop,
    Slow,
    Fast,
}

impl OrganModel {
    /// Value of `Edt_Org_kModel` in the firmware: `B3, Vox, Farfisa, Pipe1, Pipe2, B3 Bass` = 0..5
    /// (the B3 Bass model is [`OrganLayer::b3_bass_mode`](super::OrganLayer) on `B3` here).
    ///
    /// VERIFIED: the model to routine map (string pool `0xC02C75F4`, chain step `0xC022F060`,
    /// `docs/research/organ-model-paths.md`). ASSUMED: the value order matches the UI order.
    /// Check: `tools/arm_model_paths.py` (routine slots of models 0..5).
    pub const fn firmware_value(self) -> u8 {
        match self {
            Self::B3 => 0,
            Self::Vox => 1,
            Self::Farfisa => 2,
            Self::Pipe1 => 3,
            Self::Pipe2 => 4,
        }
    }

    /// Tone source this model uses when [`ToneWheelSource::ModelDefault`] is selected.
    ///
    /// VERIFIED (model to routine map, `docs/research/organ-model-paths.md`): only the firmware
    /// models Pipe1 and Pipe2 install the 92-wheel bank (`0x122620`) and its mix stage
    /// (`0x12268F`); B3, Farfisa and B3 Bass install no generator in PNO Core1 and Vox installs
    /// the 84-oscillator bank `0x12272D`. Vox takes that bank by default since D292 (opt out with
    /// `OrganLayer::legacy_vox`). B3 takes the `B3Wheels` generator by default since D225 (opt
    /// out with `OrganLayer::legacy_b3`; the generator `0x121BBE` is VERIFIED, its host is the
    /// open item of OPEN-QUESTIONS). The Farfisa tone source is not located, so it keeps the
    /// `Legacy` model (ASSUMED).
    /// Check: `tools/arm_model_paths.py` (routine slots of models 0..5).
    pub const fn default_tone_source(self) -> ToneWheelSource {
        match self {
            Self::Pipe1 | Self::Pipe2 => ToneWheelSource::Firmware,
            Self::Vox => ToneWheelSource::Vox,
            Self::B3 => ToneWheelSource::B3Wheels,
            Self::Farfisa => ToneWheelSource::Legacy,
        }
    }
}

/// Source of the tonewheel (oscillator bank) waveform and phase arithmetic.
///
/// Default is [`ToneWheelSource::ModelDefault`]: `Firmware` on the Pipe models, `Legacy` on the
/// others ([`OrganModel::default_tone_source`]).
///
/// CORRECTION (`docs/research/organ-model-paths.md`, VERIFIED): the 92-wheel bank is installed by
/// the firmware organ models Pipe1 / Pipe2 only. The earlier attribution to the B3 model is
/// disproved; the bank algorithm, ladder and weights stay VERIFIED against the SHARC oracle.
/// Checks: `tools/arm_model_paths.py`, `rust_bank_matches_python_reference_model`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ToneWheelSource {
    /// Pick the source from the model ([`OrganModel::default_tone_source`]).
    #[default]
    ModelDefault,
    /// PNO Core1 oscillator-bank parity: `u32` phase, `phase >> 20` into the 4096-point firmware
    /// `x` table, no interpolation, exact 12-TET pitches (`docs/research/organ-tonewheel-bank.md`).
    /// Algorithm and ladder VERIFIED; the role is the Pipe organ bank (models Pipe1 / Pipe2).
    /// Forcing it on `B3` is an experiment only (attribution disproved); Vox and Farfisa ignore
    /// it (they use `Legacy`).
    /// Checks: `tools/arm_model_paths.py`, `rust_bank_matches_python_reference_model`.
    Firmware,
    /// Pre-bank waveform: float phase, Hammond gear ratios, sine plus ad hoc low-wheel harmonics
    /// (ASSUMED).
    Legacy,
    /// Opt-in Vox note oscillator bank (`vox_bank.rs`, spec section 3.1.6): the PNO Core1 post
    /// stage `0x12272D` and output stage `0x1229B3`, installed by firmware model 1. Applies to
    /// [`OrganModel::Vox`] only; other models fall back to their default source.
    Vox,
    /// B3 generator `0x121BBE` of PNO core 1: the firmware pitch ladder (12 oscillators, octave
    /// doubling, `ssfr` rounding; VERIFIED to 2.5e-11 against the oracle) and the measured wheel
    /// tables, one wheel per note. Default of the `B3` model since D225 (not in B3 Bass mode;
    /// `legacy_b3` opts out). The per-key weights and per-note amplitudes of the
    /// firmware are not modelled yet (`docs/research/b3-generator.md`). Applies to `B3` only; the
    /// other models fall back to `Legacy`.
    /// Check: `steps_match_the_oracle_fits`.
    B3Wheels,
    /// Farfisa generator `0x122A71` of PNO core 1: 12 top-octave phase accumulators with an 8 or 9
    /// row octave ladder of soft pulse waves (`farfisa_wheels.rs`, spec section 3.1.8). Opt-in: the
    /// processor `0x122B85` (weights, filters) is not modelled. Applies to `Farfisa` only; the other
    /// models fall back to their default source.
    FarfisaWheels,
}

impl ToneWheelSource {
    /// Source in force for `model`: `ModelDefault` resolves per model, an explicit `Firmware`
    /// applies to `B3` (experiment) and the Pipe models, and falls back to `Legacy` on Vox and
    /// Farfisa, which have no 92-wheel bank.
    pub const fn resolve(self, model: OrganModel) -> Self {
        match (self, model) {
            (Self::ModelDefault, m) => m.default_tone_source(),
            (Self::Vox, OrganModel::Vox) => Self::Vox,
            (Self::Vox, m) => m.default_tone_source(),
            (Self::Firmware, OrganModel::Vox | OrganModel::Farfisa) => Self::Legacy,
            (Self::B3Wheels, m) if !matches!(m, OrganModel::B3) => Self::Legacy,
            (Self::FarfisaWheels, OrganModel::Farfisa) => Self::FarfisaWheels,
            (Self::FarfisaWheels, m) => m.default_tone_source(),
            (explicit, _) => explicit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_table_and_defaults() {
        assert_eq!(HAMMOND_GEAR_RATIOS.len(), 12);
        assert_eq!(HAMMOND_GEAR_RATIOS[9], (88, 64));
        assert_eq!(ToneWheelSource::default(), ToneWheelSource::ModelDefault);
        assert_eq!(ScannerMode::default(), ScannerMode::Off);
        assert_eq!(ROTARY_CROSSOVER_HZ, 800.0);
        assert_eq!(ROTARY_BASS_HORN_BALANCES[0], (0.70, 0.30));
        assert_eq!(ROTARY_BASS_HORN_BALANCES[4], (0.30, 0.70));
        assert_eq!(NUM_TONEWHEELS, 91);
    }

    #[test]
    fn model_to_source_mapping() {
        use OrganModel::*;
        let fw = [(B3, 0), (Vox, 1), (Farfisa, 2), (Pipe1, 3), (Pipe2, 4)];
        for (m, v) in fw {
            assert_eq!(m.firmware_value(), v);
        }
        // D292: the Vox firmware bank is the model default
        assert_eq!(Vox.default_tone_source(), ToneWheelSource::Vox);
        assert_eq!(
            ToneWheelSource::ModelDefault.resolve(Vox),
            ToneWheelSource::Vox
        );
        // D225: the B3 generator is the model default
        assert_eq!(B3.default_tone_source(), ToneWheelSource::B3Wheels);
        assert_eq!(
            ToneWheelSource::ModelDefault.resolve(B3),
            ToneWheelSource::B3Wheels
        );
        assert_eq!(Farfisa.default_tone_source(), ToneWheelSource::Legacy);
        assert_eq!(
            ToneWheelSource::ModelDefault.resolve(Farfisa),
            ToneWheelSource::Legacy
        );
        for m in [Pipe1, Pipe2] {
            assert_eq!(
                ToneWheelSource::ModelDefault.resolve(m),
                ToneWheelSource::Firmware
            );
            assert_eq!(ToneWheelSource::Legacy.resolve(m), ToneWheelSource::Legacy);
        }
        // explicit Firmware: B3 experiment honoured, Vox/Farfisa have no 92-wheel bank
        assert_eq!(
            ToneWheelSource::Firmware.resolve(B3),
            ToneWheelSource::Firmware
        );
        assert_eq!(
            ToneWheelSource::Firmware.resolve(Vox),
            ToneWheelSource::Legacy
        );
        assert_eq!(
            ToneWheelSource::Firmware.resolve(Farfisa),
            ToneWheelSource::Legacy
        );
    }

    /// `docs/research/data/organ-model-paths.csv` (`tools/arm_model_paths.py`): the routine each
    /// `Edt_Org_kModel` value installs, rows `layer, model value, name, event, generator slot,
    /// generator, ...`.
    #[test]
    fn model_values_and_default_sources_follow_the_installed_routines() {
        let csv = include_str!("../../../../docs/research/data/organ-model-paths.csv");
        let models = [
            (OrganModel::B3, "B3"),
            (OrganModel::Vox, "Vox"),
            (OrganModel::Farfisa, "Farfisa"),
            (OrganModel::Pipe1, "Pipe1"),
            (OrganModel::Pipe2, "Pipe2"),
        ];
        for (model, name) in models {
            let row: Vec<&str> = csv
                .lines()
                .map(|l| l.split(',').collect::<Vec<_>>())
                .find(|f| f[0] == "0" && f[2] == name)
                .unwrap();
            assert_eq!(row[1], model.firmware_value().to_string(), "{name}");
            let bank = row[5] == "0x122620";
            let source = model.default_tone_source();
            assert_eq!(bank, source == ToneWheelSource::Firmware, "{name}");
            assert_eq!(
                row[5] == "0x12272d",
                source == ToneWheelSource::Vox,
                "{name}"
            );
        }
    }

    /// The 800 Hz literal (`0xC00DB130`) and the balance names (`0xC02C20D8`, 8 bytes each) of
    /// the v1.66 ARM code.
    #[test]
    fn the_crossover_and_balance_steps_are_the_arm_literals() {
        use super::super::vox_data::{arm_code_v166, code_word};
        let Some(code) = arm_code_v166() else { return };
        assert_eq!(code_word(&code, 0x0D_B130), ROTARY_CROSSOVER_HZ.to_bits());
        for (i, (bass, horn)) in ROTARY_BASS_HORN_BALANCES.iter().enumerate() {
            let at = 0x2C_20D8 + 8 * i;
            let name = code[at..at + 8].split(|&b| b == 0).next().unwrap();
            let want = format!("{:.0}/{:.0}", bass * 100.0, horn * 100.0);
            assert_eq!(std::str::from_utf8(name).unwrap(), want);
        }
    }

    /// The ladder of the B3 generator `0x121BBE` is the image's twelve words at `DM 0x95172`
    /// (`tools/organ_b3_gen.py scan` fits the oracle's ring to it within 2.5e-11).
    #[test]
    fn the_b3_ladder_is_the_image_words() {
        let Some(sram) = super::super::vox_data::image_pno_sram() else {
            return;
        };
        for (k, &want) in crate::organ::b3_wheels::PHASE_INC.iter().enumerate() {
            let word = crate::dsp_image::ldr::dm_word(&sram, 0x9_5172 + k as u32);
            assert_eq!(word, want, "pitch class {k}");
        }
    }
}
