//! `\0sty` chunk of an `.nsmp4`: the per-sample preset a normal sample load writes into the Synth
//! layer (manual p.29, p.37: "Amp Env and Velocity are set to values defined in the Sample").
//!
//! The chunk is 92 bytes (library 4.1) or 108 bytes (4.2, 13 factory samples carry an extension
//! table). Only the bytes below are decoded; the rest (the 12-byte groups at `+45..+80`, the
//! triplets at `+14..+24` and `+82..+88`) is not understood and stays open
//! ([sample-style-chunk](../../../../docs/research/sample-style-chunk.md) s5).
//!
//! | Byte | Field | Law |
//! |---|---|---|
//! | `+3` | amp velocity setting `0..=3` | stored as is |
//! | `+7` | vibrato rate | `0` = none (the 5.5 Hz default, raw 74), else raw = byte - 1 |
//! | `+79` | Amp release knob `0..=127` | first of three values; 108-byte records with `+95 == 1` use `+98` |
//!
//! Amp attack is the knob 0 (0.5 ms) and decay the knob 127 (Hold) for every sample: the chunk has
//! no byte for them (186 of 213 factory sample layers store attack knob 0, 203 store decay Hold).
//! The filter is Off (manual p.29); the chunk has no filter field.
//!
//! EMPIRICAL (all rules): fitted against the stored values of the 213 factory SAMPLES layers
//! (`sample_style_probe`, `tools/sample_style_decode.py`, Factory Restore RevK v1.66). A layer
//! that keeps its preset stores these values, a programmer's edit breaks the match: amp velocity
//! 178 of 213 (83.6 %), vibrato rate 202 of 213 (94.8 %), release 149 of 213 (70.0 %), decay Hold
//! 203 of 213 (95.3 %), attack knob 0 186 of 213 (87.3 %). The ARM routine that reads the chunk
//! was not traced, so a layer with a single edit is the only error model.

use super::presets::{ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE, ENV_RELEASE_MS_TABLE};
use serde::{Deserialize, Serialize};

/// Shortest chunk that holds every decoded byte.
pub const STY_MIN_LEN: usize = 82;
const AMP_VELOCITY: usize = 3;
const VIBRATO_RATE: usize = 7;
const RELEASE: usize = 79;
/// Extension flag and release byte of the 108-byte (library 4.2) record.
const EXT_FLAG: usize = 95;
const EXT_RELEASE: usize = 98;
/// Stored vibrato raw of the menu default 5.5 Hz (`2 + 6 * 74 / 127`).
pub const VIBRATO_RAW_DEFAULT: u8 = 74;
/// Amp envelope knobs every sample preset uses (attack 0.5 ms, decay Hold).
pub const PRESET_ATTACK_KNOB: usize = 0;
/// Decay knob 127 is Hold (`ENV_DECAY_MS_TABLE[127]` = 45 s).
pub const PRESET_DECAY_KNOB: usize = 127;

/// Per-sample preset decoded from the `\0sty` chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleStyle {
    /// Amp velocity setting `0..=3`.
    pub amp_velocity: u8,
    /// Amp release knob `0..=127` (index into `ENV_RELEASE_MS_TABLE`).
    pub release_knob: u8,
    /// Vibrato rate raw `0..=127` (`2 + 6 * raw / 127` Hz).
    pub vibrato_rate_raw: u8,
}

impl SampleStyle {
    /// Decodes the chunk payload; `None` when it is shorter than [`STY_MIN_LEN`].
    pub fn parse(payload: &[u8]) -> Option<Self> {
        if payload.len() < STY_MIN_LEN {
            return None;
        }
        let extended = payload.len() > EXT_RELEASE && payload[EXT_FLAG] == 1;
        let release = if extended {
            payload[EXT_RELEASE]
        } else {
            payload[RELEASE]
        };
        let vib = payload[VIBRATO_RATE];
        Some(Self {
            amp_velocity: payload[AMP_VELOCITY].min(3),
            release_knob: release.min(127),
            vibrato_rate_raw: if vib == 0 {
                VIBRATO_RAW_DEFAULT
            } else {
                (vib - 1).min(127)
            },
        })
    }

    /// Amp attack, seconds (knob 0).
    pub fn attack_sec(&self) -> f32 {
        ENV_ATTACK_MS_TABLE[PRESET_ATTACK_KNOB] / 1000.0
    }

    /// Amp decay, seconds (Hold, 45 s).
    pub fn decay_sec(&self) -> f32 {
        ENV_DECAY_MS_TABLE[PRESET_DECAY_KNOB] / 1000.0
    }

    /// Amp release, seconds.
    pub fn release_sec(&self) -> f32 {
        ENV_RELEASE_MS_TABLE[usize::from(self.release_knob)] / 1000.0
    }

    /// Vibrato rate, Hz.
    pub fn vibrato_rate_hz(&self) -> f32 {
        2.0 + 6.0 * f32::from(self.vibrato_rate_raw) / 127.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(len: usize) -> Vec<u8> {
        vec![0; len]
    }

    #[test]
    fn short_chunks_are_rejected() {
        assert_eq!(SampleStyle::parse(&chunk(STY_MIN_LEN - 1)), None);
        assert!(SampleStyle::parse(&chunk(STY_MIN_LEN)).is_some());
    }

    #[test]
    fn bytes_map_to_the_preset_fields() {
        // Carina Accordion 1 (factory 4.1): +3 = 2, +7 = 65, +79 = 0x28
        let mut c = chunk(92);
        c[3] = 2;
        c[7] = 65;
        c[79] = 0x28;
        let s = SampleStyle::parse(&c).unwrap();
        assert_eq!(s.amp_velocity, 2);
        assert_eq!(s.release_knob, 40);
        assert_eq!(s.vibrato_rate_raw, 64);
        assert!((s.vibrato_rate_hz() - 5.0236).abs() < 1e-3, "5.024 Hz");
        assert_eq!(s.release_sec(), ENV_RELEASE_MS_TABLE[40] / 1000.0);
    }

    #[test]
    fn vibrato_byte_zero_is_the_menu_default() {
        let s = SampleStyle::parse(&chunk(92)).unwrap();
        assert_eq!(s.vibrato_rate_raw, VIBRATO_RAW_DEFAULT);
        assert!((s.vibrato_rate_hz() - 5.496).abs() < 1e-3, "5.5 Hz default");
    }

    #[test]
    fn the_extended_record_reads_its_own_release_byte() {
        let mut c = chunk(108);
        c[79] = 49;
        c[98] = 53;
        assert_eq!(SampleStyle::parse(&c).unwrap().release_knob, 49, "flag off");
        c[95] = 1;
        assert_eq!(SampleStyle::parse(&c).unwrap().release_knob, 53, "flag on");
    }

    #[test]
    fn attack_and_decay_are_the_fixed_preset_knobs() {
        let s = SampleStyle::parse(&chunk(92)).unwrap();
        assert_eq!(s.attack_sec(), 0.0005);
        assert_eq!(s.decay_sec(), 45.0, "Hold");
    }

    #[test]
    fn values_are_clamped() {
        let mut c = chunk(92);
        c[3] = 9;
        c[79] = 250;
        c[7] = 255;
        let s = SampleStyle::parse(&c).unwrap();
        assert_eq!((s.amp_velocity, s.release_knob), (3, 127));
        assert_eq!(s.vibrato_rate_raw, 127);
    }
}
