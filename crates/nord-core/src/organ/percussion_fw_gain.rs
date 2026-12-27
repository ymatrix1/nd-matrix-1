//! Firmware dry gain of the B3 percussion, default since D1314a (`--b3-percussion-gain off`).
//!
//! Research: `docs/research/organ-percussion-oracle.md`, D289. The real ARM writes `DM 0xB44C0 = 0.7`
//! (`0x3F333332`) when `kB3PercEnable` is on and `1.0` when it is off, Slow and Fast alike. A Soft
//! level edit then writes `1.0` again (`docs/research/organ-percussion-soft-dry.md`), which the
//! engine follows by default; `--legacy-b3-percussion-soft-dry` keeps 0.7 for Soft too. The B3
//! processor `0x121E2B` on the firmware machine scales its whole output by that word: with the same
//! key words the output of the enabled block is exactly 0.700000 of the disabled block's (test
//! `organ::b3_bass_fw::perc_oracle`). The legacy native dip is `0.708` for Normal only and only
//! while the percussion envelope is above `1e-4`.

use super::{OrganLayer, OrganModel};

/// VERIFIED: the ARM sends `DM 0xB44C0 = 0x3F333332` with Normal percussion on, one ulp under
/// `0.7_f32` (`organ/b3_perc_fw.rs::perc_block`, `tests::the_dry_gain_is_the_arm_word`, oracle
/// ratio 0.700000 in `perc_oracle.rs`).
/// Using it for Soft too is the legacy behaviour (`--legacy-b3-percussion-soft-dry`).
pub(super) const PERC_ON_DRY_GAIN: f32 = f32::from_bits(0x3F33_3332);

impl OrganLayer {
    /// Switches the firmware percussion dry gain (`--b3-percussion-gain`); default on.
    pub fn set_percussion_fw_gain(&mut self, on: bool) {
        self.percussion_fw_gain = on;
    }

    /// Whether the firmware percussion dry gain is on.
    pub fn percussion_fw_gain_on(&self) -> bool {
        self.percussion_fw_gain
    }

    /// Keeps the percussion partial to the B3 model, B3 Bass excluded, as the firmware does
    /// On by default in the engine and in `FirmwareOptions` (`--percussion-b3-only off` and
    /// `--legacy-all` play the partial on every model that sums drawbars). VERIFIED (v1.66): with
    /// the percussion on, a key writes no other word on Vox, Farfisa, Pipe or B3 Bass
    /// (`tools/arm_perc_models.py`), D1503.
    pub fn set_percussion_b3_only(&mut self, on: bool) {
        self.percussion_b3_only = on;
    }

    /// Whether [`Self::set_percussion_b3_only`] is on.
    #[must_use]
    pub fn percussion_b3_only_on(&self) -> bool {
        self.percussion_b3_only
    }

    /// Leaves the drawbars at full level with Soft percussion. On in the engine and in
    /// `FirmwareOptions` by default (D1598a, `--legacy-b3-percussion-soft-dry`); off in a bare
    /// layer. VERIFIED (v1.66, run): the ARM ends a Soft level edit with `DM 0xB44C0 = 1.0`
    /// (`tools/arm_organ_perc.py`); only Normal leaves 0.7. EMPIRICAL (run, not repeated): a
    /// program recall with Soft ends the same way
    /// (`docs/research/organ-percussion-soft-dry.md`).
    /// Check: `tools/arm_organ_perc.py` (Soft ends at `0xB44C0 = 1.0`).
    pub fn set_percussion_soft_dry(&mut self, on: bool) {
        self.percussion_soft_dry = on;
    }

    /// Whether [`Self::set_percussion_soft_dry`] is on.
    #[must_use]
    pub fn percussion_soft_dry_on(&self) -> bool {
        self.percussion_soft_dry
    }

    /// The `DM 0xB44C0` value of the current percussion setting.
    pub(super) fn percussion_dry_word(&self) -> f32 {
        if self.percussion_enabled && !(self.percussion_soft && self.percussion_soft_dry) {
            PERC_ON_DRY_GAIN
        } else {
            1.0
        }
    }

    /// Whether this layer may add the percussion partial.
    pub(super) fn percussion_partial_allowed(&self) -> bool {
        !self.percussion_b3_only || (self.model == OrganModel::B3 && !self.b3_bass_mode)
    }

    /// The drawbar bus scale of the percussion: the legacy dip (`0.708` for Normal while the
    /// envelope sounds, else 1.0) or, with `percussion_fw_gain` (on by default since D1314a), the firmware `DM 0xB44C0` (0.7
    /// while the percussion is enabled, 1.0 otherwise), on B3 layers only. The firmware envelope
    /// (`percussion_fw_env.rs`) implies the latter: a dip that follows its envelope would step the
    /// held drawbars up by 3 dB when it ends.
    pub(super) fn percussion_dip(&self) -> f32 {
        if self.model != OrganModel::B3 {
            return 1.0;
        }
        if self.percussion_fw_gain || self.percussion_fw_env_active() {
            return self.percussion_dry_word();
        }
        if self.percussion_enabled && !self.percussion_soft && self.percussion_env > 1e-4 {
            0.708
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::types::NUM_TONEWHEELS;

    fn sum(fw: bool, enabled: bool, soft: bool, env: f32) -> f32 {
        let mut o = OrganLayer::new(48_000.0);
        o.percussion_enabled = enabled;
        o.percussion_soft = soft;
        o.set_percussion_fw_gain(fw);
        // the envelope opt-out too: it implies the firmware dry gain
        o.set_percussion_fw_env(false);
        o.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
        o.note_on(69);
        o.percussion_env = env; // note_on starts the envelope at 1.0
        let mut buses = [[0.0f32; NUM_TONEWHEELS]; 2];
        buses[0][45] = 1.0;
        o.sum_drawbars(&buses, 1)[0]
    }

    #[test]
    fn soft_dry_takes_the_dip_off_soft_percussion_only() {
        let dip = |soft, soft_dry, enabled| {
            let mut o = OrganLayer::new(48_000.0);
            o.percussion_enabled = enabled;
            o.percussion_soft = soft;
            o.set_percussion_soft_dry(soft_dry);
            o.percussion_dip()
        };
        assert_eq!(dip(true, false, true), PERC_ON_DRY_GAIN, "default");
        assert_eq!(dip(true, true, true), 1.0);
        assert_eq!(dip(false, true, true), PERC_ON_DRY_GAIN, "Normal keeps it");
        assert_eq!(dip(true, true, false), 1.0);
    }

    #[test]
    fn switched_off_keeps_the_legacy_dip_only_for_sounding_normal_percussion() {
        let base = sum(false, false, false, 0.0);
        assert!((sum(false, true, false, 1.0) / base - 0.708).abs() < 1e-6);
        assert_eq!(sum(false, true, true, 1.0), base);
        assert_eq!(sum(false, true, false, 0.0), base);
    }

    #[test]
    fn opt_in_is_the_firmware_dry_gain_for_soft_and_decayed_percussion_too() {
        let base = sum(true, false, false, 0.0);
        for (soft, env) in [(false, 1.0), (true, 1.0), (true, 0.0), (false, 0.0)] {
            assert!(
                (sum(true, true, soft, env) / base - 0.7).abs() < 1e-6,
                "{soft} {env}"
            );
        }
        assert_eq!(sum(true, false, true, 1.0), base);
    }

    #[test]
    fn the_firmware_envelope_keeps_the_dry_gain_constant_while_percussion_is_on() {
        // The envelope ends after 0.28 to 0.84 s; the held drawbars must not step up with it.
        for (soft, env) in [(false, 1.0), (false, 0.0), (true, 1.0), (true, 0.0)] {
            let mut o = OrganLayer::new(48_000.0);
            o.set_percussion_fw_env(true);
            o.percussion_soft = soft;
            o.percussion_env = env;
            assert_eq!(o.percussion_dip(), PERC_ON_DRY_GAIN, "{soft} {env}");
            o.percussion_enabled = false;
            assert_eq!(o.percussion_dip(), 1.0);
        }
    }

    #[test]
    fn the_firmware_level_ratios_hold_on_the_default_b3_weight_path() {
        let partial = |soft: bool| {
            let run = |perc: f32| {
                let mut o = OrganLayer::new(48_000.0);
                o.set_percussion_fw_env(true);
                o.percussion_fast_decay = false;
                o.percussion_soft = soft;
                o.drawbars = [0; 9];
                o.note_on(60);
                o.percussion_env = perc;
                o.sum_b3_weights(&[1.0; NUM_TONEWHEELS])
            };
            run(1.0) - run(0.0)
        };
        let ratio = partial(true) / partial(false);
        assert!((ratio - 0.3337).abs() < 2e-4, "{ratio}");
    }

    #[test]
    fn the_switch_reads_back_and_other_models_are_untouched() {
        let mut o = OrganLayer::new(48_000.0);
        assert!(o.percussion_fw_gain_on(), "default since D1314a");
        o.set_percussion_fw_gain(false);
        assert!(!o.percussion_fw_gain_on());
        o.set_percussion_fw_gain(true);
        assert!(o.percussion_fw_gain_on());
        o.model = OrganModel::Vox;
        o.percussion_enabled = true;
        assert_eq!(o.percussion_dip(), 1.0);
    }

    #[test]
    fn b3_only_silences_the_partial_on_the_other_models_and_nothing_else() {
        use crate::organ::types::ToneWheelSource;
        // wheel 57 is the 2nd harmonic of note 69; only the percussion reaches it here
        let partial = |model: OrganModel, bass: bool, b3_only: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.model = model;
            o.b3_bass_mode = bass;
            o.tonewheel_source = ToneWheelSource::Legacy;
            o.legacy_b3 = true;
            o.set_percussion_b3_only(b3_only);
            assert_eq!(o.percussion_b3_only_on(), b3_only);
            o.drawbars = [0, 0, 8, 0, 0, 0, 0, 0, 0];
            o.note_on(69);
            let mut buses = [[0.0f32; NUM_TONEWHEELS]; 2];
            buses[0][57] = 1.0;
            o.sum_drawbars(&buses, 1)[0]
        };
        let others = [
            (OrganModel::Farfisa, false),
            (OrganModel::Pipe1, false),
            (OrganModel::Vox, false),
            (OrganModel::B3, true),
        ];
        for (model, bass) in others {
            assert!(partial(model, bass, false) > 0.01, "{model:?} {bass}");
            assert_eq!(partial(model, bass, true), 0.0, "{model:?} {bass}");
        }
        let b3 = |b3_only| partial(OrganModel::B3, false, b3_only);
        assert!(b3(true) > 0.01);
        assert_eq!(b3(true), b3(false));
    }

    /// `DM 0xB44C0` of the ARM's block with the percussion on (`tools/arm_organ_perc.py`
    /// regenerates it); the constant is that word within one ulp.
    #[test]
    fn the_dry_gain_is_the_arm_word() {
        let block = crate::organ::b3_perc_fw::perc_block(true, false, false);
        let word = block.iter().find(|w| w.0 == 0xB44C0).unwrap().1;
        assert!(word.abs_diff(PERC_ON_DRY_GAIN.to_bits()) <= 1, "{word:#x}");
    }

    #[test]
    fn the_dry_gain_is_the_word_of_the_arm_edit_capture() {
        let csv = include_str!("../../../../docs/research/data/arm-edit-capture-detail.csv");
        let row = csv
            .lines()
            .find(|l| l.contains("Edt_Org_Preset_kB3PercEnable,1,") && l.contains(",0xb44c0,"))
            .expect("the capture of percussion on");
        let word = row.rsplit(',').next().unwrap().trim_start_matches("0x");
        assert_eq!(
            u32::from_str_radix(word, 16).unwrap(),
            PERC_ON_DRY_GAIN.to_bits()
        );
    }
}
