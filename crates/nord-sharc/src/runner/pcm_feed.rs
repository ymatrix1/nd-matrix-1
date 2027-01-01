//! Decoded PCM feed of the SY source ring (the unpacker bypassed): the library form of the
//! `pcm` command of `sharc-ref` (`src/bin/sharc_ref/pcm_ring.rs`, D150, D154), for the live SY
//! model. It keeps the 128 frame source ring of one voice filled ahead of the resampler read
//! position with consecutive stereo frames and adds the frames written to the unpacker credit word,
//! so the voice never calls the unpacker (and its ring is not overwritten).
//!
//! Which stroke a voice reads comes from the voice itself: the stream address the ARM writes to
//! its record (sample and stroke), else the zone pitch word (stroke only).
//!
//! Provenance (the numbers are those of `pcm_ring.rs`):
//! - Ring base `DM(rec + 0x31)`, 128 frames, interleaved left / right words: `EMPIRICAL`
//!   (`sy-smp-audio.md` s3, recorded run and record dump; no test).
//! - Read position `DM(rec + 0x2B) >> 25` is the ring frame index: `EMPIRICAL` for the initial
//!   value (frame 125), `EMPIRICAL` that it advances with the resampler read index.
//! - Keeping 96 frames written ahead: `EMPIRICAL` (D154, `sample-gaps.md`).
//! - The credit word `rec + 0x10` takes the frames written (listing `0x20A5` reading, no test): `EMPIRICAL`; the
//!   firmware subtracts 128 per ring pass: `EMPIRICAL` (D154).
//! - Stream address of a voice, `DM(rec + 0x0A)` blocks of [`BLOCK_WORDS`] plus `DM(rec + 0x0B)`
//!   words: an address inside the data of the stroke (data start word `\0stk` header `+0x12`,
//!   usually less than [`START_WINDOW`] after it), plus one block per library entry before the
//!   sample: `EMPIRICAL` (OS v1.66, `sample-pitch-census.md` s11).

use std::sync::Arc;

use crate::core::Core;

use super::live_sy::{REC_BASE, REC_STRIDE};

/// Ring frames of the SY source ring.
pub const RING_FRAMES: i64 = 128;
/// Default frames kept written ahead of the read position.
pub const DEFAULT_AHEAD: i64 = 96;
/// The pair block of voices 0 and 1 (one block per two voices, [`ZONE_STRIDE`] apart).
/// VERIFIED (`tools/verify_nord_sharc_provenance.py`: `pcm_feed.sy_zone_boot_init`): in the v1.66 ARM
/// boot log, the last write to words 8 and 9 of each of 28 pair blocks is [`UNITY_WORD`]. The log is
/// ARM emulator output: `uv run --with unicorn python tools/arm_bulk_tables.py capture
/// target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin --out target/bulk` writes
/// `target/bulk/boot_log.jsonl`. EMPIRICAL (census run, `sample-pitch-census.md` s1,
/// `tools/sample_pitch_census.py`; the address itself is found in the ARM image): words 8 and 9 are
/// the zone pitch words of the two voices, and the ARM later sends the words of the sample's zones there.
const ZONE_BLOCK: u32 = 0x9219E;
const ZONE_STRIDE: u32 = 22;
/// The word the ARM boot writes to every voice (0.05). VERIFIED (the same boot log check,
/// `tools/verify_nord_sharc_provenance.py`: `pcm_feed.sy_zone_boot_init`). EMPIRICAL (the census
/// above): it means no zone yet.
const UNITY_WORD: u32 = 0x3D4C_CCCD;

/// Record words of the stream address: block and word in the block.
const BLOCK_FIELD: u32 = 0x0A;
const OFFSET_FIELD: u32 = 0x0B;
/// Words of a stream address block.
pub const BLOCK_WORDS: u32 = 0x4000;
/// Most voices start less than this many words after their stroke's data start (532 of 635 over
/// the SAMPLE programs; the rest up to `0x7200`), so it only breaks ties.
pub const START_WINDOW: u32 = 0x1000;
/// A zone word this close is the voice's zone: Unison detunes by up to 16 cents, the next zone
/// is at least a semitone away.
const SAME_ZONE_CENTS: f32 = 50.0;

/// DM address of the zone pitch word of SY voice `voice`.
pub fn zone_word_address(voice: u32) -> u32 {
    ZONE_BLOCK + ZONE_STRIDE * (voice / 2) + 8 + voice % 2
}
const RING_BASE_FIELD: u32 = 0x31;
const PHASE_FIELD: u32 = 0x2B;
const CREDIT_FIELD: u32 = 0x10;

/// One stroke the ring can take.
#[derive(Debug, Clone)]
pub struct Stroke {
    /// Zone pitch word of the zone that plays it.
    pub word: f32,
    /// Stream address of its data start, and its length in words.
    pub start: u32,
    pub words: u32,
    /// Interleaved left / right ring frames.
    pub frames: Vec<f32>,
}

/// The strokes of the bound samples, shared by the feeds of their voices.
pub type Zones = Arc<[Stroke]>;

/// Distance of two zone words on the pitch (log) scale.
fn word_gap(a: f32, b: f32) -> f32 {
    (a / b).log2().abs()
}

/// The stroke a voice with zone word `word` and stream address `address` reads. The address must
/// lie in the stroke. Two samples can cover one address, so a stroke of the voice's zone word
/// comes first, then one the address is within [`START_WINDOW`] of the start of.
fn by_address(strokes: &[Stroke], word: f32, address: u32) -> Option<usize> {
    let gap = |s: &Stroke| match word.is_normal() && word > 0.0 {
        true => 1200.0 * word_gap(word, s.word),
        false => 0.0,
    };
    strokes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let into = address.checked_sub(s.start).filter(|d| *d < s.words)?;
            let cents = gap(s);
            let rank = (cents > SAME_ZONE_CENTS, into >= START_WINDOW);
            Some((i, rank, cents, into))
        })
        .min_by(|a, b| a.1.cmp(&b.1).then(a.2.total_cmp(&b.2)).then(a.3.cmp(&b.3)))
        .map(|c| c.0)
}

/// Per-voice feed state.
#[derive(Debug, Clone)]
pub struct PcmFeed {
    pub voice: u32,
    /// Interleaved left / right frames (`2 * frames` values), ring scaled.
    pub samples: Vec<f32>,
    /// The strokes of the bound samples: the ring takes the one the ARM picked for the voice,
    /// `samples` while there is none ([`PcmFeed::with_zones`]).
    pub zones: Zones,
    /// `(zone word, stream address)` last seen and the stroke chosen for them.
    chosen: Option<(u32, u32, Option<usize>)>,
    /// Source frames written so far.
    pub written: i64,
    /// Unwrapped read position in source frames.
    pub pos: i64,
    last_idx: Option<i64>,
    pub ahead: i64,
}

impl PcmFeed {
    pub fn new(voice: u32, samples: Vec<f32>) -> Self {
        Self {
            voice,
            samples,
            zones: Arc::new([]),
            chosen: None,
            written: 0,
            pos: 0,
            last_idx: None,
            ahead: DEFAULT_AHEAD,
        }
    }

    /// Follows the stroke the ARM picks (sample, key, layer octave, velocity): by the voice's
    /// stream address, else by the zone word nearest to the voice's on the pitch (log) scale,
    /// because a fine tune or Unison scales the word. ASSUMED for a tune of exactly +-50 cents
    /// between two zones a semitone apart, where either could be meant.
    pub fn with_zones(mut self, zones: Zones) -> Self {
        self.zones = zones;
        self
    }

    /// Picks the stroke for the zone word `bits` and stream `address`. A choice stands while both
    /// do, and while only the address moves to where no stroke starts (a running stream).
    fn choose(&mut self, bits: u32, address: u32) {
        if self.chosen.is_none_or(|c| (c.0, c.1) != (bits, address)) {
            let word = f32::from_bits(bits);
            let known = bits != UNITY_WORD && word.is_normal() && word > 0.0;
            let pick = by_address(&self.zones, word, address).or_else(|| match self.chosen {
                Some((b, _, i)) if b == bits => i,
                _ => known
                    .then(|| {
                        let gap = |z: &Stroke| word_gap(word, z.word);
                        let all = self.zones.iter().enumerate();
                        all.min_by(|a, b| gap(a.1).total_cmp(&gap(b.1)))
                            .map(|z| z.0)
                    })
                    .flatten(),
            });
            self.chosen = Some((bits, address, pick));
        }
    }

    /// Advances the read position to ring frame `idx`; the source frames to write now.
    fn advance(&mut self, idx: i64) -> std::ops::Range<i64> {
        match self.last_idx {
            None => self.pos = idx - RING_FRAMES,
            Some(last) => self.pos += (idx - last).rem_euclid(RING_FRAMES),
        }
        self.last_idx = Some(idx);
        let from = self.written;
        let target = (self.pos + self.ahead).max(from);
        self.written = target;
        from..target
    }

    /// Left and right value of source frame `n` of `data` (zeros outside it).
    fn frame(data: &[f32], n: i64) -> (f32, f32) {
        let at = usize::try_from(n).ok().map(|n| 2 * n);
        at.and_then(|a| Some((*data.get(a)?, *data.get(a + 1)?)))
            .unwrap_or((0.0, 0.0))
    }

    /// Writes the next frames into the ring before an audio interrupt. A voice without a ring
    /// base yet (before its prepare state) is skipped.
    pub fn apply(&mut self, core: &mut Core) -> Result<(), String> {
        let bad = |a: u32| format!("pcm feed: bad address {a:#x}");
        let rec = REC_BASE + REC_STRIDE * self.voice;
        let base = core.dm_read(rec + RING_BASE_FIELD).map_err(bad)?;
        if base == 0 {
            return Ok(());
        }
        let idx = i64::from(core.dm_read(rec + PHASE_FIELD).map_err(bad)? >> 25);
        let new = self.advance(idx);
        let credit = new.end - new.start;
        let (word, address) = match self.zones.is_empty() {
            true => (0, 0),
            false => {
                let word = core.dm_read(zone_word_address(self.voice)).map_err(bad)?;
                let block = core.dm_read(rec + BLOCK_FIELD).map_err(bad)?;
                let offset = core.dm_read(rec + OFFSET_FIELD).map_err(bad)?;
                let address = block.wrapping_mul(BLOCK_WORDS).wrapping_add(offset);
                (word, address)
            }
        };
        // copied out so the ring state can advance while the stroke is borrowed
        let zones = Arc::clone(&self.zones);
        self.choose(word, address);
        let data = match self.chosen.and_then(|c| c.2) {
            Some(i) => zones.get(i).map_or(&self.samples, |s| &s.frames),
            None => &self.samples,
        };
        for n in new {
            let (l, r) = Self::frame(data, n);
            let slot = base + 2 * (n.rem_euclid(RING_FRAMES) as u32);
            core.dm_write(slot, l.to_bits()).map_err(bad)?;
            core.dm_write(slot + 1, r.to_bits()).map_err(bad)?;
        }
        if credit > 0 {
            let word = core.dm_read(rec + CREDIT_FIELD).map_err(bad)?;
            core.dm_write(
                rec + CREDIT_FIELD,
                (word as i32).wrapping_add(credit as i32) as u32,
            )
            .map_err(bad)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advance_tracks_wrap_and_writes_ahead_once() {
        let mut f = PcmFeed::new(0, vec![0.0; 1000]);
        assert_eq!(f.advance(125), 0..93);
        assert_eq!(f.advance(127), 93..95);
        assert_eq!(f.advance(1), 95..97);
        assert_eq!(f.pos, 1);
        assert_eq!(f.advance(1), 97..97);
    }

    /// Voice 0 with a ring at `base` and the ARM's zone word `word`: one `apply`, the first
    /// ring frame written.
    fn first_frame(f: &mut PcmFeed, word: u32) -> (f32, f32) {
        let mut core = Core::new(&vec![0u8; 0x24_0000]);
        let (rec, base) = (REC_BASE, 0x9_6000);
        core.dm_write(rec + RING_BASE_FIELD, base).unwrap();
        core.dm_write(rec + PHASE_FIELD, 0).unwrap();
        core.dm_write(zone_word_address(f.voice), word).unwrap();
        // the first apply only takes the read position; the second writes
        f.apply(&mut core).unwrap();
        core.dm_write(rec + PHASE_FIELD, 40 << 25).unwrap();
        f.apply(&mut core).unwrap();
        let mut at = |i| f32::from_bits(core.dm_read(base + i).unwrap());
        (at(0), at(1))
    }

    #[test]
    fn the_ring_takes_the_stroke_of_the_zone_word_the_arm_wrote() {
        let stroke = |word, value| Stroke {
            word,
            start: 0x10_0000,
            words: 0,
            frames: vec![value; 512],
        };
        let strokes =
            || -> Zones { Arc::new([stroke(0.04, 1.0), stroke(0.02, 2.0), stroke(0.01, 3.0)]) };
        let feed = || PcmFeed::new(0, vec![9.0; 512]).with_zones(strokes());
        assert_eq!(first_frame(&mut feed(), 0.02f32.to_bits()), (2.0, 2.0));
        // a fine tune scales the word: the nearest zone, on the pitch (log) scale
        let fine = 0.01f32 * 2f32.powf(40.0 / 1200.0);
        assert_eq!(first_frame(&mut feed(), fine.to_bits()), (3.0, 3.0));
        // above the geometric mean of 0.01 and 0.02 but below their midpoint: the log scale picks
        // 0.02, a linear distance would pick 0.01
        assert_eq!(first_frame(&mut feed(), 0.0146f32.to_bits()), (2.0, 2.0));
        // no zone word yet (boot value, or nothing): the default stroke
        for none in [UNITY_WORD, 0] {
            assert_eq!(first_frame(&mut feed(), none), (9.0, 9.0));
        }
        let mut plain = PcmFeed::new(0, vec![9.0; 512]);
        assert_eq!(first_frame(&mut plain, 0.02f32.to_bits()), (9.0, 9.0));
        assert_eq!(zone_word_address(3), 0x9219E + 22 + 9);
    }

    #[test]
    fn the_stream_address_picks_the_sample_and_stroke_over_the_zone_word() {
        let stroke = |word, start, value| Stroke {
            word,
            start,
            words: 0x3000,
            frames: vec![value; 512],
        };
        // two samples with a zone of the same word, the second one block further on
        let strokes: Zones = Arc::new([
            stroke(0.02, 0x2_E146, 1.0),
            stroke(0.02, 0x1D_5687 + BLOCK_WORDS, 2.0),
            stroke(0.04, 0x1D_0000 + BLOCK_WORDS, 3.0),
        ]);
        // the second sample's stroke, `0xEB9` words in, past the whole of the third's window
        assert_eq!(by_address(&strokes, 0.02, 0x1D_A540), Some(1));
        assert_eq!(by_address(&strokes, 0.02, 0x2_E2C0), Some(0));
        assert_eq!(by_address(&strokes, 0.02, 0x100), None);
        assert_eq!(by_address(&strokes, 0.02, 0x2_E146 + 0x3000), None);
        let mut f = PcmFeed::new(0, vec![9.0; 512]).with_zones(strokes);
        f.choose(0.02f32.to_bits(), 0x1D_A540);
        assert_eq!(f.chosen.and_then(|c| c.2), Some(1));
        // the zone word ranks before the window: an octave-off stroke that starts just before
        // the address loses to the voice's zone further in (`Soul Str Layer`, key 36)
        let two: Zones = Arc::new([stroke(0.04, 0x10_1000, 1.0), stroke(0.02, 0x10_0000, 2.0)]);
        assert_eq!(by_address(&two, 0.02, 0x10_1200), Some(1));
        // a running stream past every stroke keeps the choice; a new word chooses again
        f.choose(0.02f32.to_bits(), 0x40_0000);
        assert_eq!(f.chosen.and_then(|c| c.2), Some(1));
        f.choose(0.04f32.to_bits(), 0x40_0000);
        assert_eq!(f.chosen.and_then(|c| c.2), Some(2));
    }

    #[test]
    fn frames_outside_the_data_are_zero() {
        let f = PcmFeed::new(0, vec![1.0, 2.0, 3.0, 4.0]);
        assert_eq!(PcmFeed::frame(&f.samples, 1), (3.0, 4.0));
        assert_eq!(PcmFeed::frame(&f.samples, 2), (0.0, 0.0));
        assert_eq!(PcmFeed::frame(&f.samples, -1), (0.0, 0.0));
    }
}
