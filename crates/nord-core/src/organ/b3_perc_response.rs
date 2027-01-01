//! What the B3 processor does to a percussion weight on the way to the output
//! (`--b3-percussion-weights on`).
//!
//! Spec: `docs/specs/organ-engine.md` section 3.4.3. Research:
//! `docs/research/organ-percussion-response.md`. `0x121E2B` does not sum the percussion window
//! like a drawbar window: the partial runs through its own path, with a gain that depends on the
//! ring word, and the dry gain `0xB44C0` does not reach it. So the native partial is
//! `W_perc(key) x R(k) x A'(k)` on the wheel of the harmonic, `k` the ring word, outside the dry
//! dip. `A'` is the ring amplitude the key-down leaves on a wheel the percussion item writes
//! after the drawbar item.

use super::b3_bass_gen::GenWeights;
use super::b3_bass_tables::AllocTables;
use super::b3_keys::{fold_wheel, wheel_gain_table, LEGACY_TOP_WHEEL, TOP_WHEEL};
use super::b3_perc_weights::{ring_word, B3PercWeights};
use super::b3_tail::tail_gain;
use super::types::NUM_TONEWHEELS;
use super::OrganLayer;

/// VERIFIED: the line of the percussion window over the line of the drawbar window at the same
/// weight and ring word (dry gain 1, gain word `G = 0`, percussion block normal slow with a full
/// envelope), measured on the bit exact processor `0x121E2B`
/// (`b3_bass_fw::perc_response_oracle`, OS v1.66, max error 2e-3 re-run).
/// Check: `the_committed_response_table_matches_the_processor`.
const RESPONSE_CSV: &str = include_str!("../../../../docs/research/data/b3-perc-response.csv");
/// Ring words the percussion weights reach.
const WORDS: usize = 79;

/// The path gain of every ring word, built at setup time.
#[derive(Debug)]
pub(super) struct PercPath {
    /// `R(k) x A'(k)` per ring word.
    gain: [f32; WORDS],
    /// The same over wheel tables without the processor tail (`--b3-tail off`): the response is
    /// measured relative to the drawbar line, which carries the tail gain.
    untailed: [f32; WORDS],
}

impl PercPath {
    pub(super) fn new(tables: &AllocTables) -> Self {
        let mut gain = [0.0f32; WORDS];
        for line in RESPONSE_CSV.lines().skip(1) {
            if let Some((k, r)) = line.split_once(',') {
                if let (Ok(k), Ok(r)) = (k.parse::<usize>(), r.parse::<f32>()) {
                    if let Some(slot) = gain.get_mut(k) {
                        *slot = r;
                    }
                }
            }
        }
        let ring = GenWeights::new(tables);
        let mut untailed = [0.0f32; WORDS];
        for k in 0..WORDS {
            gain[k] *= ring.repeat_ratio(36 + k);
            let hz = 440.0 * 2.0f32.powf((36 + k) as f32 / 12.0 - 69.0 / 12.0);
            untailed[k] = gain[k] * tail_gain(hz);
        }
        Self { gain, untailed }
    }

    /// Path gain of the partial of `key` (the transposed key); 0 where no window word takes it.
    #[inline]
    pub(super) fn gain(&self, key: i32, third: bool, tail: bool, top_fold: bool) -> f32 {
        let table = if tail { &self.gain } else { &self.untailed };
        ring_word(key, third, top_fold).map_or(0.0, |k| table[k])
    }
}

impl OrganLayer {
    /// Sum of the firmware partials of the held keys over the wheel bus, envelope and level words
    /// included. It does not take the dry dip (VERIFIED, D465).
    /// Check: `b44be_scales_the_partial_linearly_and_b44c0_does_not_touch_it`.
    pub(super) fn sum_b3_perc_partial(
        &self,
        table: &B3PercWeights,
        shift: i32,
        bus: &[f32; NUM_TONEWHEELS],
    ) -> f32 {
        let third = self.percussion_third_harmonic;
        let off = if third { 19 } else { 12 };
        let level = self.percussion_level_ratio();
        let top_fold = self.b3_top_fold_on();
        let top = if top_fold {
            TOP_WHEEL
        } else {
            LEGACY_TOP_WHEEL
        };
        let mut sum = 0.0;
        for (note, _) in self.held_notes.iter().enumerate().filter(|(_, &h)| h) {
            let key = note as i32 + shift;
            let wheel = fold_wheel(key - 24 + off, top);
            sum += self.note_gains[note]
                * self.perc_env_for(note)
                * level
                * table.weight(key, third, top_fold)
                * table.path().gain(key, third, self.b3_tail, top_fold)
                * wheel_gain_table(self.b3_wheel_gain_fw)[wheel - 12]
                * bus[wheel];
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organ::b3_keys::WHEEL_GAIN;

    fn path() -> PercPath {
        PercPath::new(&AllocTables::synthetic())
    }

    #[test]
    fn the_response_table_has_one_row_per_ring_word() {
        let rows: Vec<usize> = RESPONSE_CSV
            .lines()
            .skip(1)
            .map(|l| l.split_once(',').unwrap().0.parse().unwrap())
            .collect();
        assert_eq!(rows, (0..WORDS).collect::<Vec<_>>());
    }

    #[test]
    fn the_gain_follows_the_ring_word_of_the_key_and_harmonic() {
        let p = path();
        // key 60 = ring word 36: response 4.265 times the repeat ratio of note 72
        let ratio = GenWeights::new(&AllocTables::synthetic()).repeat_ratio(72);
        assert!(ratio < 1.0);
        let want = 4.265_41 * ratio;
        assert!((p.gain(60, false, true, true) / want - 1.0).abs() < 2e-3);
        // the 3rd harmonic of a key is the ring word of the key a fifth up
        assert_eq!(p.gain(60, true, true, true), p.gain(67, false, true, true));
        // outside the 79 ring words
        for (key, third) in [(23, false), (103, false), (16, true), (96, true)] {
            assert_eq!(p.gain(key, third, true, false), 0.0, "{key} {third}");
        }
    }

    /// Key 103 with the 3rd harmonic sits past the window: it sounds an octave down, and not at
    /// all with `--legacy-b3-top-fold`.
    #[test]
    fn a_top_key_partial_follows_the_fold_switch() {
        let table = B3PercWeights::new(&[100; 256], &AllocTables::synthetic());
        let mut o = OrganLayer::new(48_000.0);
        o.tonewheel_source = crate::organ::ToneWheelSource::B3Wheels;
        o.percussion_enabled = true;
        o.percussion_third_harmonic = true;
        o.note_on(103);
        let bus = [1.0; NUM_TONEWHEELS];
        assert!(o.sum_b3_perc_partial(&table, 0, &bus) > 0.0);
        o.set_b3_top_fold(false);
        assert_eq!(o.sum_b3_perc_partial(&table, 0, &bus), 0.0);
    }

    #[test]
    fn without_the_tail_the_partial_takes_the_tail_gain_of_its_wheel() {
        let p = path();
        // key 60, 2nd harmonic: note 72, 523.25 Hz
        let ratio = p.gain(60, false, false, true) / p.gain(60, false, true, true);
        assert!((ratio - tail_gain(523.251_1)).abs() < 1e-4, "{ratio}");
    }

    /// The whole weight path with the drawbars silent: only the partial sounds, without the dry
    /// dip and at the firmware level words.
    #[test]
    fn the_partial_skips_the_dry_dip_and_follows_the_level_words() {
        let partial = |fast: bool, soft: bool| {
            let mut o = OrganLayer::new(48_000.0);
            o.percussion_enabled = true;
            o.percussion_fast_decay = fast;
            o.percussion_soft = soft;
            o.drawbars = [0; 9];
            let table = B3PercWeights::new(&[100; 256], &AllocTables::synthetic());
            o.b3_weights
                .set_perc_weights(Some(std::sync::Arc::new(table)));
            o.note_on(60);
            o.percussion_env = 1.0;
            let mut bus = [0.0f32; NUM_TONEWHEELS];
            bus[48] = 1.0; // the wheel of note 72
            for _ in 0..200 {
                o.sum_b3_weights(&bus);
            }
            (o.sum_b3_weights(&bus), o.level_law().bus_gain())
        };
        let (got, bus_gain) = partial(false, false);
        let weight = 100.0 * 127.0 / 524_288.0;
        let want = bus_gain * weight * path().gain(60, false, true, true) * WHEEL_GAIN[36];
        assert!((got / want - 1.0).abs() < 1e-5, "{got} {want}");
        for ((fast, soft), ratio) in [
            ((true, false), 1.45),
            ((false, true), 0.3337),
            ((true, true), 0.4838),
        ] {
            let got = partial(fast, soft).0 / got;
            assert!((got - ratio).abs() < 2e-4, "{fast} {soft} {got}");
        }
    }
}
