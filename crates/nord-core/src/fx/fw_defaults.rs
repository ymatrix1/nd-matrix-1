//! Firmware default FX parameters (`--fx-defaults firmware`, opt-in for `reverb_mix`).
//!
//! The ARM edit-parameter table holds one default word per `Edt_*` id (`arm-edit-params.csv`,
//! the D97 method). `tools/fx_defaults.py` converts them to the emulator's units and writes
//! `fw_defaults_table.rs`; this file applies the table to a [`LayerFxChain`]. It matters only
//! for an engine with no program loaded: `apply_fx_chain` overwrites every field on a load.
//!
//! VERIFIED (default words and start state): `docs/research/data/fx-defaults.csv`, checked by
//! `python tools/fx_defaults.py --check`, and `docs/research/fx-defaults-flip.md` (D203, D308).
//! Seven of the eight words are the default in `LayerFxChain::new` (D308); `reverb_mix` joined
//! them in D410 (`kRvbAmt` 38 / 127, the firmware reverb routine is the default). The two Mod
//! rates in Hz are not: `--fx-defaults-firmware` is what moves a bare chain to them.

use super::fw_defaults_table::FW_DEFAULTS;
use super::LayerFxChain;
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

/// Hz of a Mod phase increment word: 32 bits a cycle, one stage call every two DSP frames
/// (`docs/research/fx-mod-call-rate.md`).
const fn mod_word_hz(word: u32) -> f32 {
    (word as f64 * FIRMWARE_FRAME_RATE_HZ / 2.0 / 4_294_967_296.0) as f32
}

/// VERIFIED: Mod 1 rate of a fresh layer. `kFx1Rate` 64 on the boot type A-PAN writes the word
/// `0x103200` (`docs/research/fx-mod-call-rate.md`; boot words `docs/research/fx-defaults.md` s4),
/// 5.363 Hz. Checked by `the_default_mod_rates_are_the_boot_words_in_hz`. No hardware clip.
const FW_MOD1_RATE_HZ: f32 = mod_word_hz(0x0010_3200);
/// VERIFIED (see [`FW_MOD1_RATE_HZ`]): Mod 2 rate of a fresh layer, `kFx2Rate` 64 on the boot type
/// PHAS, word `0x28E62`, 0.846 Hz.
///
/// Check: `the_mod_rates_are_the_words_of_the_boot_types`.
const FW_MOD2_RATE_HZ: f32 = mod_word_hz(0x0002_8E62);

impl LayerFxChain {
    /// Sets every chain field of the table and the two Mod rates in Hz to the firmware default,
    /// unless a program was loaded into this chain: a default must not overwrite saved program settings (bean ns4-3o4j).
    /// The marker is part of `FxParams`, so a clipboard copy of the FX of a loaded layer also marks
    /// the paste target as loaded (its amounts are a program's amounts).
    pub fn apply_firmware_defaults(&mut self) {
        if !self.program_loaded {
            self.reset_to_firmware_defaults(true);
            // not in the generated table: the `--fx-defaults-reset*` ablations keep their fields
            self.mod1_rate_hz = FW_MOD1_RATE_HZ;
            self.mod2_rate_hz = FW_MOD2_RATE_HZ;
        }
    }

    /// Writes the table words regardless of a loaded program (the audit's preset reset);
    /// `with_reverb` false skips `reverb_mix`.
    pub fn reset_to_firmware_defaults(&mut self, with_reverb: bool) {
        for &(field, v) in FW_DEFAULTS.iter() {
            if with_reverb || field != "reverb_mix" {
                *self.default_field(field) = v;
            }
        }
    }

    /// The current value of every field the table names, in table order (for censuses).
    pub fn default_words(&mut self) -> Vec<(&'static str, f32)> {
        FW_DEFAULTS
            .iter()
            .map(|&(field, _)| (field, *self.default_field(field)))
            .collect()
    }

    /// Mutable access to the field a `FW_DEFAULTS` row names.
    fn default_field(&mut self, field: &str) -> &mut f32 {
        match field {
            "mod1_amount" => &mut self.mod1_amount,
            "mod2_amount" => &mut self.mod2_amount,
            "eq_mid_freq_hz" => &mut self.eq_mid_freq_hz,
            "comp_amount" => &mut self.comp_amount,
            "delay_time_ms" => &mut self.delay_time_ms,
            "delay_mix" => &mut self.delay_mix,
            "delay_feedback" => &mut self.delay_feedback,
            "reverb_mix" => &mut self.reverb_mix,
            other => panic!("FW_DEFAULTS names an unknown field: {other}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_row_lands_in_its_field() {
        let mut c = LayerFxChain::new(48_000.0);
        c.apply_firmware_defaults();
        for &(field, v) in FW_DEFAULTS.iter() {
            assert_eq!(*c.default_field(field), v, "{field}");
        }
    }

    #[test]
    fn seven_words_match_engine_defaults_and_reverb_mix_stays_opt_in() {
        let base = LayerFxChain::new(48_000.0);
        let mut c = LayerFxChain::new(48_000.0);
        c.apply_firmware_defaults();
        assert_eq!(base.delay_time_ms, 250.0);
        assert_eq!(c.delay_time_ms, base.delay_time_ms);
        assert!((base.comp_amount - 0.748).abs() < 1e-3);
        assert_eq!(c.comp_amount, base.comp_amount);
        assert_eq!(c.mod1_amount, base.mod1_amount);
        assert_eq!(c.mod2_amount, base.mod2_amount);
        assert_eq!(c.eq_mid_freq_hz, base.eq_mid_freq_hz);
        assert_eq!(c.delay_mix, base.delay_mix);
        assert_eq!(c.delay_feedback, base.delay_feedback);
        // D410: the bare layer starts from the `kRvbAmt` 38 boot word as well
        assert!((base.reverb_mix - 0.2992).abs() < 1e-3);
        assert!((c.reverb_mix - 0.2992).abs() < 1e-3);
    }

    #[test]
    fn the_default_mod_rates_are_the_boot_words_in_hz() {
        let phaser = crate::fx::fw_mod2_data::WORDS_0[0];
        assert_eq!(phaser, (-32, 0x2_8E62));
        assert!((FW_MOD2_RATE_HZ - mod_word_hz(phaser.1)).abs() < 1e-6);
        assert!((FW_MOD1_RATE_HZ - 5.3628).abs() < 1e-3);
        assert!((FW_MOD2_RATE_HZ - 0.8464).abs() < 1e-3);
        let base = LayerFxChain::new(48_000.0);
        assert_eq!((base.mod1_rate_hz, base.mod2_rate_hz), (4.0, 0.8));
        let mut c = LayerFxChain::new(48_000.0);
        c.apply_firmware_defaults();
        assert_eq!(c.mod1_rate_hz, FW_MOD1_RATE_HZ);
        assert_eq!(c.mod2_rate_hz, FW_MOD2_RATE_HZ);
        // a loaded program keeps its own rates, also under the reset ablations
        let mut loaded = LayerFxChain::new(48_000.0);
        loaded.program_loaded = true;
        loaded.mod1_rate_hz = 2.0;
        loaded.apply_firmware_defaults();
        loaded.reset_to_firmware_defaults(true);
        assert_eq!(loaded.mod1_rate_hz, 2.0);
    }

    #[test]
    fn a_loaded_chain_keeps_its_program_unless_reset() {
        let mut c = LayerFxChain::new(48_000.0);
        c.program_loaded = true;
        c.mod1_amount = 0.9;
        c.apply_firmware_defaults();
        assert_eq!(c.mod1_amount, 0.9);
        c.reset_to_firmware_defaults(false);
        assert!((c.mod1_amount - 0.503937).abs() < 1e-5);
        assert!((c.reverb_mix - 0.2992).abs() < 1e-3, "reset7 keeps reverb");
    }

    #[test]
    fn default_words_lists_the_table_fields_in_order() {
        let mut c = LayerFxChain::new(48_000.0);
        c.apply_firmware_defaults();
        let w = c.default_words();
        assert_eq!(w.len(), FW_DEFAULTS.len());
        for (a, b) in w.iter().zip(FW_DEFAULTS.iter()) {
            assert_eq!(a, b);
        }
    }

    #[test]
    fn applying_twice_is_idempotent() {
        let mut a = LayerFxChain::new(48_000.0);
        a.apply_firmware_defaults();
        let mut b = LayerFxChain::new(48_000.0);
        b.apply_firmware_defaults();
        b.apply_firmware_defaults();
        for &(f, _) in FW_DEFAULTS.iter() {
            assert_eq!(*a.default_field(f), *b.default_field(f));
        }
    }

    #[test]
    fn the_mod_rates_are_the_words_of_the_boot_types() {
        let csv = include_str!("../../../../docs/research/data/fx-type-words.csv");
        for (head, hz) in [
            ("Fx1,0,0xc02baf54,1,-32,", FW_MOD1_RATE_HZ),
            ("Fx2,0,0xc02bb1e8,1,-32,", FW_MOD2_RATE_HZ),
        ] {
            let row = csv.lines().find(|l| l.starts_with(head)).unwrap();
            let word = row.split(',').nth(6).unwrap();
            let word = u32::from_str_radix(&word[2..], 16).unwrap();
            assert_eq!(hz, mod_word_hz(word), "{head}");
        }
    }
}
