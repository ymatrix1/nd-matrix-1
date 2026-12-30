//! What a sample says about Unison, in its `\0map` chunk: the neighbour keys of every key, the
//! stereo width of each Unison setting and the level of the centre voice at setting 3.
//!
//! VERIFIED (LLE, `tools/sample_unison_check.py`,
//! [synth-sample-unison](../../../../docs/research/synth-sample-unison.md)): the voices the ARM
//! sends for a note are those these fields give.

/// The per-key table: 128 entries of 10 bytes from `+6`, the four neighbour keys in the last four.
const KEYS_AT: usize = 6 + 6;
const KEY_STRIDE: usize = 10;
/// The `\0map` chunk version of every factory sample; other versions are not read.
const MAP_VERSION: u32 = 21;
/// Three width bytes (percent), one per Unison setting.
const WIDTH_AT: usize = 0x510;
/// Three `u16 BE` detune words for Unison settings 1, 2 and 3.
/// ASSUMED (manual OS v1.66 ARM disassembly `0xC01E5534`, `0xC01E5934`, `0xC01E58DC`,
/// `0xC01E219C..0xC01E21AC`; no committed check yet): `raw * 25` in units of `1/65536` semitone
/// (`raw * 2500 / 65536` cents). Confirm with an LLE probe on a non-default sample (`0x50A=30`).
const DETUNE_AT: usize = 0x508;
/// Default factory raw detune words (`0`, `15` -> `0.5722` c, `40` -> `1.5259` c).
pub const DEFAULT_DETUNE_RAW: [u16; 3] = [0, 15, 40];
/// Third of four 3-byte gains from `0x517`: the centre voice at setting 3, `2^20` = 1.0.
/// In OS v1.66 `bank0_CODE.bin`, the Unison voice builder reads `0x517` (`+0x2C8`) at
/// `0xC01E5528` (setting 1), `0x51A` (`+0x2D0`) at `0xC01E5928` (setting 2), and `0x51D`
/// (`+0x2D8`) at `0xC01E58D0` (setting 3); `0x520` is stored at `+0x298` and not read there.
const CENTRE_AT: usize = 0x51D;
const CENTRE_UNITY: u32 = 1 << 20;
/// The map chunk up to the zone record count.
const BLOCK_END: usize = 0x524;

/// The Unison fields of one sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleUnison {
    /// Per key, the keys `[a, b, c, d]` whose zones the extra voices play: `c` / `d` for the
    /// first one, `a` / `b` for the second.
    pub keys: [[u8; 4]; 128],
    /// Stereo width in percent at settings 1, 2 and 3.
    pub width: [u8; 3],
    /// Raw `u16 BE` detune words at settings 1, 2 and 3 (`map[0x508..0x50E]`).
    /// Converted to cents via [`Self::detune_cents`] (`raw * 25 * 100 / 65536`).
    pub detune_raw: [u16; 3],
    /// Gain of the centre voice at setting 3 in Q20.
    pub centre_q20: u32,
}

impl SampleUnison {
    /// [`Self::parse`] of a `\0map` chunk of `version`, `None` for a version other than 21.
    #[must_use]
    pub fn parse_chunk(version: u32, map: &[u8]) -> Option<Self> {
        (version == MAP_VERSION).then(|| Self::parse(map)).flatten()
    }

    /// The fields of a `\0map` chunk payload, `None` when it is too short or they are not the
    /// layout read here (a width over 100 %, a centre gain of zero or over 1.0, no neighbour key).
    #[must_use]
    pub fn parse(map: &[u8]) -> Option<Self> {
        let block = map.get(..BLOCK_END)?;
        let mut keys = [[0u8; 4]; 128];
        for (k, entry) in keys.iter_mut().enumerate() {
            entry.copy_from_slice(block.get(KEYS_AT + k * KEY_STRIDE..)?.get(..4)?);
        }
        let width = [block[WIDTH_AT], block[WIDTH_AT + 1], block[WIDTH_AT + 2]];
        let detune_raw = [
            u16::from_be_bytes([block[DETUNE_AT], block[DETUNE_AT + 1]]),
            u16::from_be_bytes([block[DETUNE_AT + 2], block[DETUNE_AT + 3]]),
            u16::from_be_bytes([block[DETUNE_AT + 4], block[DETUNE_AT + 5]]),
        ];
        let centre_q20 = u32::from_be_bytes([
            0,
            block[CENTRE_AT],
            block[CENTRE_AT + 1],
            block[CENTRE_AT + 2],
        ]);
        let usable = width.iter().all(|&w| w <= 100)
            && (1..=CENTRE_UNITY).contains(&centre_q20)
            && keys.iter().flatten().any(|&k| k != 0);
        usable.then_some(Self {
            keys,
            width,
            detune_raw,
            centre_q20,
        })
    }

    /// The centre voice's gain at setting 3.
    #[must_use]
    pub fn centre_gain(&self) -> f32 {
        self.centre_q20 as f32 / CENTRE_UNITY as f32
    }

    /// Detune in cents for Unison setting `level` (`1..=3`), `0.0` outside that range.
    ///
    /// Matches OS v1.66 ARM `0xC01E219C..0xC01E21AC` (`add r0, r0, r0, lsl #2` twice = `raw * 25`)
    /// added to the pitch word in units of `1/65536` semitone (`0xC01E0BFC`, `fine_tune << 8`).
    #[must_use]
    pub fn detune_cents(&self, level: u8) -> f64 {
        let Some(raw) = self
            .detune_raw
            .get(usize::from(level).wrapping_sub(1))
            .copied()
        else {
            return 0.0;
        };
        f64::from(raw) * 25.0 * 100.0 / 65_536.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> Vec<u8> {
        let mut m = vec![0u8; 0x526];
        for k in 0..128usize {
            let at = KEYS_AT + k * KEY_STRIDE;
            m[at..at + 4].copy_from_slice(&[k as u8, 1, 2, 3]);
        }
        m[WIDTH_AT..WIDTH_AT + 3].copy_from_slice(&[60, 70, 80]);
        m[DETUNE_AT..DETUNE_AT + 6].copy_from_slice(&[0, 0, 0, 15, 0, 40]);
        m[CENTRE_AT..CENTRE_AT + 3].copy_from_slice(&[0x08, 0x04, 0xDD]);
        m
    }

    #[test]
    fn reads_the_keys_the_widths_and_the_centre_gain() {
        let u = SampleUnison::parse(&map()).unwrap();
        assert_eq!(u.keys[0], [0, 1, 2, 3]);
        assert_eq!(u.keys[127], [127, 1, 2, 3]);
        assert_eq!(u.width, [60, 70, 80]);
        assert_eq!(u.detune_raw, [0, 15, 40]);
        assert!((u.detune_cents(1) - 0.0).abs() < 1e-9);
        assert!((u.detune_cents(2) - 0.572_204_589_843_75).abs() < 1e-9);
        assert!((u.detune_cents(3) - 1.525_878_906_25).abs() < 1e-9);
        // -6 dB, the value of most factory samples
        assert!((u.centre_gain() - 0.501_187).abs() < 1e-5);
    }

    /// A sample file that holds only a `\0map` chunk of `version`.
    fn nsmp4(version: u32) -> Vec<u8> {
        let mut data = vec![0u8; 0x3C];
        data[0..4].copy_from_slice(b"CBIN");
        data[4..8].copy_from_slice(&1u32.to_le_bytes());
        data[8..12].copy_from_slice(b"nsmp");
        data[0x2C..0x30].copy_from_slice(b"NSMP");
        let payload = map();
        data.extend_from_slice(b"\0map");
        data.extend_from_slice(&version.to_be_bytes());
        data.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        data.extend_from_slice(&payload);
        data
    }

    #[test]
    fn the_fields_reach_the_loaded_sound_from_a_version_21_map() {
        let load = |v| crate::synth::SynthSampleSound::from_nsmp4_bytes(&nsmp4(v)).unwrap();
        assert_eq!(load(21).unison.unwrap().width, [60, 70, 80]);
        assert_eq!(load(22).unison, None);
    }

    #[test]
    fn a_short_or_different_block_gives_nothing() {
        assert_eq!(SampleUnison::parse(&map()[..BLOCK_END - 1]), None);
        let mut wide = map();
        wide[WIDTH_AT] = 101;
        assert_eq!(SampleUnison::parse(&wide), None);
        let mut silent = map();
        silent[CENTRE_AT..CENTRE_AT + 3].fill(0);
        assert_eq!(SampleUnison::parse(&silent), None);
        assert_eq!(SampleUnison::parse(&vec![0u8; 0x526]), None);
    }
}
