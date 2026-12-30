//! `\0sty` chunk of an `.nsmp4`: the per-sample preset a normal sample load writes into the Synth
//! layer (manual p.29, p.37: "Amp Env and Velocity are set to values defined in the Sample").
//!
//! The chunk is 92 bytes (library 4.1) or 108 bytes (4.2, 23 factory samples carry an extension
//! table; the String special release inside it is `sample_string_release.rs`). Only the bytes below are decoded; the rest (the 12-byte groups at `+45..+80`, the
//! triplets at `+14..+24` and `+82..+88`) is not understood and stays open
//! ([sample-style-chunk](../../../../docs/research/sample-style-chunk.md) s5).
//!
//! The per-voice peaking EQ curve ([`SampleEqCurve`]) is read from `+43..+78` and `+89`.
//!
//! | Byte | Field | Law |
//! |---|---|---|
//! | `+3` | amp velocity setting `0..=3` | stored as is |
//! | `+7` | vibrato rate | `0` = none (the 5.5 Hz default, raw 74), else raw = byte - 1 |
//! | `+79` | Amp release knob `0..=127` | first of three values; 108-byte records with `+94 != 0` and `+95 == 1` use `+98` |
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
use super::sample_string_release::StringRelease;
use super::sample_vel_filter::SampleVelFilter;
use serde::{Deserialize, Serialize};

/// Shortest chunk that holds every decoded byte (`RELEASE + 3`).
///
/// ASSUMED: a bound, not a measurement. All 195 factory `.nsmp4` files have a `\0sty` chunk of 92 or
/// 108 bytes (`docs/research/sample-style-chunk.md` s1); anything shorter lacks byte `+79`.
pub const STY_MIN_LEN: usize = 82;
/// Amp velocity setting, byte `+3`.
///
/// EMPIRICAL: matches the stored Amp velocity of 178 of 213 factory SAMPLES layers (83.6 %),
/// checked by `tools/sample_style_decode.py` (`tools/tests/test_sample_style_decode.py`); the
/// misses are programmer edits. Source: Factory Restore RevK v1.66.
const AMP_VELOCITY: usize = 3;
/// Vibrato rate, byte `+7` (`0` = default, else raw + 1).
///
/// EMPIRICAL: 202 of 213 layers (94.8 %) store the rate this byte gives, same check as above.
const VIBRATO_RATE: usize = 7;
/// Amp release knob of the 92-byte record, byte `+79` (first of three values).
///
/// VERIFIED (offset and law): OS v1.66 `bank0_CODE.bin` parser copy `0xC01D2988` maps `sty` byte
/// `+79` to object `+0x224` and apply routine `0xC01C1ACC` writes `(n - 64) << 24` to block
/// `+0x1F4` (bytes `+80`/`+81` to `+0x1FC`/`+0x204`), checked by `tools/sty_parse_map.py`,
/// `tools/sty_apply_map.py`, and `tests::release_byte_offset_and_law_match_arm_maps`, max err 0.
/// EMPIRICAL (preset choice): 149 of 213 factory SAMPLES layers (70.0 %) store this release
/// knob (`tools/sample_style_decode.py`); misses are programmer edits.
const RELEASE: usize = 79;
/// Extension enable byte of the 108-byte (library 4.2) record, byte `+94`.
///
/// VERIFIED: OS v1.66 `bank0_CODE.bin` loader (`0xC01D2988`) requires both `+94 != 0` and
/// `+95 == 1` to overwrite `+79..+81` with `[+98, +101, +104]`
/// (`docs/research/sample-string-release.md` s1; 0 of 23 factory 108-byte `.nsmp4` files have
/// `(94=0, 95=1)`). Checked by `tests::the_extended_record_reads_its_own_release_byte`.
const EXT_ENABLE: usize = 94;
/// Extension flag of the 108-byte (library 4.2) record, byte `+95`.
///
/// VERIFIED: combined with [`EXT_ENABLE`] (`+94 != 0 && +95 == 1`) in OS v1.66 (`0xC01D2988`,
/// `docs/research/sample-string-release.md` s1); `(1,0)`, `(1,2)`, `(1,255)`, and `(0,1)` all
/// keep `+79`. Checked by `tests::the_extended_record_reads_its_own_release_byte`.
const EXT_FLAG: usize = 95;
/// Release byte of the 108-byte record, byte `+98`.
///
/// VERIFIED: low-key value of `[+98, +101, +104]` copied over `+79..+81` when
/// [`EXT_ENABLE`] `!= 0` and [`EXT_FLAG`] `== 1` in OS v1.66 (`0xC01D2988`,
/// `docs/research/sample-string-release.md` s1). Checked by
/// `tests::the_extended_record_reads_its_own_release_byte`.
const EXT_RELEASE: usize = 98;
/// Stored vibrato raw of the menu default 5.5 Hz (`2 + 6 * 74 / 127`).
///
/// EMPIRICAL: raw 74 is the stored rate of the layers whose byte `+7` is `0`
/// (`tools/sample_style_decode.py`).
pub const VIBRATO_RAW_DEFAULT: u8 = 74;
/// Amp attack knob every sample preset uses (0.5 ms).
///
/// EMPIRICAL: 186 of 213 layers (87.3 %) store attack knob 0; the chunk has no byte for it.
pub const PRESET_ATTACK_KNOB: usize = 0;
/// Amp decay knob every sample preset uses: 127 is Hold (`ENV_DECAY_MS_TABLE[127]` = 45 s).
///
/// EMPIRICAL: 203 of 213 layers (95.3 %) store decay Hold; the chunk has no byte for it.
pub const PRESET_DECAY_KNOB: usize = 127;

/// First byte of the three 12-byte EQ groups (keys 40, 64, 88): `frequency`, `gain at zero
/// velocity`, `gain at full velocity`, each a big-endian `i32`.
///
/// VERIFIED (ARM runs, OS v1.66): parser offsets (`tools/sty_parse_map.py`) and the object fields
/// the table builder reads (`tools/sty_apply_map.py`, `tools/arm_swept_bank_law.py`):
/// frequency in Hz, gains in tenths of a dB.
const EQ_GROUPS: usize = 43;
/// EQ width selector byte. VERIFIED: it reaches object field `+0x1C8` (`tools/sty_apply_map.py`).
const EQ_WIDTH: usize = 89;

/// The three point curve of the per-voice peaking EQ, as stored.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleEqCurve {
    /// Centre frequency in Hz at keys 40, 64 and 88.
    pub freq_hz: [i32; 3],
    /// Gain at zero velocity, tenths of a dB.
    pub gain_zero: [i32; 3],
    /// Gain at full velocity, tenths of a dB.
    pub gain_full: [i32; 3],
    /// Width selector (`0`, `1`, `2`).
    pub width: u8,
}

impl SampleEqCurve {
    /// Every gain is 0 dB: the band changes nothing.
    pub fn is_flat(&self) -> bool {
        self.gain_zero == [0; 3] && self.gain_full == [0; 3]
    }

    fn parse(payload: &[u8]) -> Self {
        let word = |at: usize| {
            payload
                .get(at..at + 4)
                .and_then(|b| b.try_into().ok())
                .map_or(0, i32::from_be_bytes)
        };
        let column = |field: usize| std::array::from_fn(|g| word(EQ_GROUPS + 12 * g + 4 * field));
        Self {
            freq_hz: column(0),
            gain_zero: column(1),
            gain_full: column(2),
            width: payload.get(EQ_WIDTH).copied().unwrap_or(0),
        }
    }
}

/// Per-sample preset decoded from the `\0sty` chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleStyle {
    /// Amp velocity setting `0..=3`.
    pub amp_velocity: u8,
    /// Amp release knob `0..=127` (index into `ENV_RELEASE_MS_TABLE`).
    pub release_knob: u8,
    /// Vibrato rate raw `0..=127` (`2 + 6 * raw / 127` Hz).
    pub vibrato_rate_raw: u8,
    /// Per-voice peaking EQ curve.
    #[serde(default)]
    pub eq: SampleEqCurve,
    /// Special release of a String sample (OS v1.30), `None` for every other sample.
    #[serde(default)]
    pub string_release: Option<StringRelease>,
    /// Velocity low-pass (`sample_vel_filter.rs`).
    #[serde(default)]
    pub vel_filter: SampleVelFilter,
}

impl SampleStyle {
    /// Decodes the chunk payload; `None` when it is shorter than [`STY_MIN_LEN`].
    pub fn parse(payload: &[u8]) -> Option<Self> {
        if payload.len() < STY_MIN_LEN {
            return None;
        }
        let extended =
            payload.len() > EXT_RELEASE && payload[EXT_ENABLE] != 0 && payload[EXT_FLAG] == 1;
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
            eq: SampleEqCurve::parse(payload),
            string_release: StringRelease::parse(payload),
            vel_filter: SampleVelFilter::parse(payload),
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
        // Carina Accordion 1 (factory 4.1): +3 = 2, +7 = 65; +79 = 0x28 is synthetic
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
        for (en, flag, want) in [
            (0, 0, 49),
            (0, 1, 49), // OS v1.66 ignores +98 when byte +94 is zero
            (1, 0, 49),
            (1, 2, 49),
            (1, 255, 49),
            (1, 1, 53),
            (2, 1, 53), // any non-zero +94 enables the extension when +95 == 1
        ] {
            c[EXT_ENABLE] = en;
            c[EXT_FLAG] = flag;
            assert_eq!(
                SampleStyle::parse(&c).unwrap().release_knob,
                want,
                "en={en} flag={flag}"
            );
        }
    }

    #[test]
    fn attack_and_decay_are_the_fixed_preset_knobs() {
        let s = SampleStyle::parse(&chunk(92)).unwrap();
        assert_eq!(s.attack_sec(), 0.0005);
        assert_eq!(s.decay_sec(), 45.0, "Hold");
    }

    #[test]
    fn the_eq_curve_is_three_signed_groups_and_a_width() {
        let mut c = chunk(92);
        assert!(SampleStyle::parse(&c).unwrap().eq.is_flat());
        for g in 0..3 {
            let at = 43 + 12 * g;
            c[at..at + 4].copy_from_slice(&(1000 * (g as i32 + 1)).to_be_bytes());
            c[at + 4..at + 8].copy_from_slice(&(-80i32).to_be_bytes());
            c[at + 8..at + 12].copy_from_slice(&(60i32).to_be_bytes());
        }
        c[89] = 2;
        let eq = SampleStyle::parse(&c).unwrap().eq;
        assert_eq!(eq.freq_hz, [1000, 2000, 3000]);
        assert_eq!((eq.gain_zero, eq.gain_full), ([-80; 3], [60; 3]));
        assert_eq!(eq.width, 2);
        assert!(!eq.is_flat());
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

    #[test]
    fn release_byte_offset_and_law_match_arm_maps() {
        let parse_csv = include_str!("../../../../docs/research/data/sty-parse-map.csv");
        let parsed: Vec<&str> = parse_csv
            .lines()
            .filter(|l| l.starts_with(&format!("{RELEASE},")))
            .collect();
        assert_eq!(parsed.len(), 1);
        assert!(
            parsed[0].starts_with(&format!("{RELEASE},0x224,")),
            "{}",
            parsed[0]
        );

        let apply_csv = include_str!("../../../../docs/research/data/sty-apply-map.csv");
        let applied: Vec<&str> = apply_csv
            .lines()
            .filter(|l| l.split(',').nth(1) == Some(&RELEASE.to_string()))
            .collect();
        assert_eq!(applied.len(), 4);
        for row in applied {
            let cols: Vec<&str> = row.split(',').collect();
            assert_eq!(cols[3], "0x1f4", "{row}");
            assert_eq!(cols[5], "(n-64)<<24", "{row}");
        }
    }
}
