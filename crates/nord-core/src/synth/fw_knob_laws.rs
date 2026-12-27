//! Knob to strip word laws of the ARM edit ids (`SynthLayer::knob_laws`, on by default since D57).
//!
//! The first edit capture wrote plain integers into the Q16.16 value cells, so every integer knob
//! saw position 0 and looked value independent. Re-driven with `knob << 16`
//! (`tools/arm_edit_knobs.py`, [`docs/research/synth-knob-laws.md`]) the ARM writes, for a layer
//! with the idle strip chain:
//!
//! | Edit id (knob 0..127) | DSP word | Law | Tag |
//! |---|---|---|---|
//! | `kAmpEnvAtk / Dcy / Rls`, `kFltEnvAtk / Dcy / Rls`, `kOscEnvAtk / Dcy / Rls`, `kGlideRate` | strip words 26..28, 29..31, 32..34, 55 | top byte (rate table index) `= knob - 64` | VERIFIED run |
//! | `kFltFreq` | common word 1 (`DM(0xE02E9)`) | top byte `= knob - 52` up to knob 117, then [`CUTOFF_TOP`] | VERIFIED run (#324) |
//! | `kFltRes`, `kOscCtrl` | common words 7, 6 | `-0.5 + knob / 127` (float32) | VERIFIED run |
//!
//! With `index = knob - 64` the rate tables of `fw_env_rates.rs` reproduce the displayed times
//! (`ENV_ATTACK_MS_TABLE`: attack ramp time `1 / cA` passes, ratio 1.00 at the first knob of every
//! plateau; `ENV_DECAY_MS_TABLE`: time constant `1 / (1 - a)` passes is `0.217 x` the displayed
//! time = `1 / ln 100`, i.e. the display is the time to fall by 40 dB), which VERIFIES the pass of
//! two SY frames that `strip_map.rs` ASSUMED. The strip chain therefore takes the rate index
//! straight from the stored knob instead of searching a table for a time.
//!
//! VERIFIED: the laws reproduce every captured ARM word of every knob; the tests below pin the
//! FNV-1a 64 of those words (the capture itself is not tracked, D128). Regenerate it from the
//! local image with `tools/arm_edit_knobs.py` and `tools/knob_laws.py`.

use super::fw_env_rates::RATE_INDEX_MAX;
use serde::{Deserialize, Serialize};

/// Rate table index of an ADR / glide knob (`top byte of the strip word = knob - 64`).
pub const RATE_KNOB_OFFSET: i32 = 64;
/// Cutoff table index offset (`top byte of common word 1 = knob - 52`, knobs 0..=117).
pub const CUTOFF_KNOB_OFFSET: i32 = 52;
/// Last knob of the straight part of the cutoff law.
pub const CUTOFF_LINEAR_LAST: u8 = 117;
/// Common word 1 of knobs 118..=127 (steeper part, clipped by the pass at `0x6A000000`).
pub const CUTOFF_TOP: [u32; 10] = [
    0x42b3_3300,
    0x4466_6680,
    0x4619_9980,
    0x47cc_cd00,
    0x4980_0000,
    0x4b33_3300,
    0x4ce6_6680,
    0x4e99_9980,
    0x504c_cd00,
    0x6a00_0000,
];
/// Display time of a decay / release knob over the exponential time constant: the displayed time
/// is the time to fall by 40 dB (`ln 100` time constants). VERIFIED against the display table:
/// `1 / (1 - a) / (F / 2)` over `ENV_DECAY_MS_TABLE` is 0.217 at the first knob of each plateau
/// (test `rate_tables_reproduce_the_displayed_times`).
pub const DECAY_DISPLAY_TAU: f32 = 0.217_147_24;

/// ADR knobs of one envelope (raw 0..=127 values of the stored program).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EnvKnobs {
    pub attack: u8,
    pub decay: u8,
    pub release: u8,
}

/// Envelope knobs of a layer: amp and filter envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StripKnobs {
    pub amp: EnvKnobs,
    pub filter: EnvKnobs,
}

/// Rate table index the ARM writes for a rate knob.
#[inline]
pub fn rate_index_for_knob(knob: u8) -> i32 {
    (i32::from(knob.min(127)) - RATE_KNOB_OFFSET).min(RATE_INDEX_MAX)
}

/// Strip word (Q31) the ARM writes for a rate knob: the index in the top byte.
#[inline]
pub fn rate_word_for_knob(knob: u8) -> i32 {
    rate_index_for_knob(knob) << 24
}

/// Common word 1 (Q31 cutoff position) the ARM writes for a `kFltFreq` knob.
pub fn cutoff_word_for_knob(knob: u8) -> i32 {
    let k = knob.min(127);
    if k <= CUTOFF_LINEAR_LAST {
        (i32::from(k) - CUTOFF_KNOB_OFFSET) << 24
    } else {
        CUTOFF_TOP[usize::from(k - CUTOFF_LINEAR_LAST - 1)] as i32
    }
}

/// Common word the ARM writes for a `kFltRes` / `kOscCtrl` knob (`-0.5 + knob / 127`). The ARM
/// multiplies by the float32 `1 / 127`; this division differs from its word by up to 8 ulp at 5
/// of 128 knobs (26, 36, 52, 72, 104; `tools/arm_edit_knobs.py` run, v1.66).
#[inline]
pub fn unit_word_for_knob(knob: u8) -> f32 {
    -0.5 + f32::from(knob.min(127)) / 127.0
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::super::tests_capture_digest::digest;

    #[test]
    fn rate_knobs_are_the_top_byte_minus_64_for_every_adr_id() {
        // Capture: amp, filter and osc ADR ids and `kGlideRate`, 8 ids of 128 words each.
        let one = |knob: u8| rate_word_for_knob(knob) as u32;
        let words = (0..8).flat_map(|_| (0..128u8).map(one));
        assert_eq!(digest(words), 0x7716_780D_D552_9325);
    }

    #[test]
    fn cutoff_words_equal_the_capture_for_every_knob() {
        let words = (0..128u8).map(|k| cutoff_word_for_knob(k) as u32);
        assert_eq!(digest(words), 0x0389_6D2C_3E5E_C6B9);
        assert_eq!(cutoff_word_for_knob(0), -52 << 24);
        assert_eq!(cutoff_word_for_knob(127), 0x6A00_0000);
    }

    #[test]
    fn resonance_and_osc_ctrl_words_are_minus_half_plus_knob_over_127() {
        // The ARM rounds `knob * (1 / 127) - 0.5`; `kFltRes` then `kOscCtrl`, 128 words each.
        let arm = |k: u8| f32::from(k) * (1.0 / 127.0) - 0.5;
        let words = (0..2).flat_map(|_| (0..128u8).map(move |k| arm(k).to_bits()));
        assert_eq!(digest(words), 0x1CE1_F3A6_13DD_0E8D);
        for k in 0..128u8 {
            let got = unit_word_for_knob(k);
            assert!((got - arm(k)).abs() < 1.0e-6, "knob {k}: {got}");
        }
    }

    fn layer_with_knobs() -> super::super::SynthLayer {
        let mut s = super::super::SynthLayer::new(48_000.0);
        // `from_knobs` below reads the default tables
        s.settled_rates = false;
        s.strip_knobs = Some(StripKnobs {
            amp: EnvKnobs {
                attack: 40,
                decay: 90,
                release: 70,
            },
            filter: EnvKnobs {
                attack: 10,
                decay: 127,
                release: 20,
            },
        });
        s
    }

    #[test]
    fn the_strip_chain_reads_the_knobs_only_when_the_flag_is_on() {
        use super::super::StripEnvRecords;
        let mut s = layer_with_knobs();
        s.knob_laws = false;
        let search = s.strip_params();
        s.knob_laws = true;
        let direct = s.strip_params();
        let k = s.strip_knobs.unwrap();
        assert_eq!(
            direct.amp,
            StripEnvRecords::from_knobs(k.amp, s.sustain_level)
        );
        assert_eq!(direct.filter, StripEnvRecords::from_knobs(k.filter, 0.0));
        assert_ne!(
            direct.amp, search.amp,
            "the cache key changed with the flag"
        );
        // filter decay knob 127 is Hold: full-scale sustain threshold
        assert_eq!(direct.filter.decay.thr, 1.0);
        s.knob_laws = false;
        assert_eq!(s.strip_params(), search);
        // a layer without knobs keeps the search whatever the flag says
        let mut plain = super::super::SynthLayer::new(48_000.0);
        plain.knob_laws = false;
        let before = plain.strip_params();
        plain.knob_laws = true;
        assert_eq!(plain.strip_params(), before);
    }

    #[test]
    fn knob_records_use_the_rate_tables_at_index_knob_minus_64() {
        use super::super::{attack_coeff, decay_release_coeff, StripEnvRecords};
        let r = StripEnvRecords::from_knobs(
            EnvKnobs {
                attack: 64,
                decay: 80,
                release: 0,
            },
            0.25,
        );
        assert_eq!(r.attack.b, attack_coeff(0.0));
        assert_eq!(r.decay.a, decay_release_coeff(16.0));
        assert_eq!(r.decay.thr, 0.25);
        assert_eq!(r.release.a, decay_release_coeff(-64.0));
    }

    #[test]
    fn rate_index_clamps_into_the_table() {
        assert_eq!(rate_index_for_knob(0), -64);
        assert_eq!(rate_index_for_knob(64), 0);
        assert_eq!(rate_index_for_knob(127), 63);
        assert_eq!(rate_index_for_knob(200), 63);
    }

    #[test]
    fn rate_tables_reproduce_the_displayed_times() {
        use super::super::strip_map::{attack_seconds, decay_seconds};
        use crate::cbin::presets::{ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE};
        // First knob of every 16: the displayed value starts a plateau of the rate table.
        for knob in (0..112u8).step_by(16) {
            let idx = rate_index_for_knob(knob);
            let atk = attack_seconds(idx) * 1000.0 / ENV_ATTACK_MS_TABLE[usize::from(knob)];
            assert!((atk - 1.0).abs() < 0.02, "attack knob {knob}: ratio {atk}");
            let dcy = decay_seconds(idx) * 1000.0 / ENV_DECAY_MS_TABLE[usize::from(knob)];
            assert!(
                (dcy / DECAY_DISPLAY_TAU - 1.0).abs() < 0.04,
                "decay knob {knob}: ratio {dcy}"
            );
        }
    }
}
