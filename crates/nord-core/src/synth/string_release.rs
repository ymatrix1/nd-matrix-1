//! The special release of String samples (OS v1.30), opt-in `--sample-string-release`.
//!
//! On key up a second gain runs beside the Amp envelope. It starts at 1 and drops fast to a level
//! below 1, one step per DSP pass (2 frames):
//!
//! `y = target + (y - target) * c`
//!
//! | Quantity | Law (`A`, `B`, `C` are the [`StringRelease`] curves at the key) |
//! |---|---|
//! | table index of the key | `key + 4`, curves through indexes 40, 64, 88 (keys 36, 60, 84), flat outside, rounded down |
//! | release position | `x = (knob - 64 + C - max(C)) / 128` |
//! | weight | `w = clip((x - 0.03) * 10, -0.5, 0.5) + 0.5` |
//! | target | `level(round((A - 64) + (128 - A) * w))`, see [`level`] |
//! | `c` | Amp release rate table at index `B - 64` |
//!
//! So a short Amp release drops the string by up to `level(A - 64)` (about -20 dB near middle C on
//! the factory samples) within some 30 ms and leaves the Amp release as the tail; turning the
//! release up fades the effect out, and it is gone once `x >= 0.08`. A held key or pedal keeps
//! `y = 1`.
//!
//! VERIFIED (ARM and PNO core 2 run of the full machine, OS v1.66, factory program "Fast
//! Quintet" with the sample Spitfire String Quintet 4.2; `tools/sty_string_release.py lle`):
//! target and `c` for 9 release knobs and 5 keys, `y = 1` with the pedal held, one step per pass.
//! VERIFIED (static reading of PNO core 2 at `0x124EB1`): `y` multiplies both channels of the
//! voice. Its effect on the sound was not heard: PNO core 2 has no sample audio in this harness.

use super::{SynthLayer, SynthOscMode, SynthVoice};
use crate::cbin::presets::ENV_RELEASE_MS_TABLE;
use crate::cbin::StringRelease;
use crate::organ::FIRMWARE_FRAME_RATE_HZ;

/// VERIFIED: DSP frames of one pass (D237), and one `y` step per pass, checked by
/// `tools/sty_string_release.py lle` (test `the_drop_follows_the_dsp_pass_rate_at_any_host_rate`).
const FRAMES_PER_PASS: f32 = 2.0;
/// VERIFIED: the DSP reads its per-key tables at `key + 4` (keys 48 and 60 of six factory
/// programs; keys 36 to 96 checked by `tools/sty_string_release.py lle`). ASSUMED: `key` carries
/// the layer octave as the pitch does (`sample_key`).
const KEY_INDEX_OFFSET: i32 = 4;
/// VERIFIED: table indexes of the three curve points, every word the ARM sends
/// (`tools/sty_string_release.py arm`).
const ANCHORS: [i32; 3] = [40, 64, 88];
/// VERIFIED: the weight `clip((x - 0.03) * 10, -0.5, 0.5) + 0.5` (PNO core 2 at `0x1272A5`), read
/// statically and checked at knobs 66, 70 and 75 by `tools/sty_string_release.py lle`.
const WEIGHT_CENTRE: f32 = 0.03;
/// VERIFIED: the slope of the same weight, checked by `tools/sty_string_release.py lle`.
const WEIGHT_SLOPE: f32 = 10.0;
/// First table position of the straight top of [`level`].
const LEVEL_KNEE: i32 = 116;
/// Slope of the straight part, `1 / 46` per position.
const LEVEL_LINEAR_SPAN: f32 = 46.0;
/// dB polynomial of [`level`] below the knee, in `n / 128`.
const LEVEL_DB_POLY: [f64; 6] = [
    -54.017_392,
    63.520_257,
    7.158_296,
    -33.167_629,
    60.871_647,
    -46.524_437,
];

/// Gain of level position `-64..=64`: the DSP table at `0xB10D6`.
///
/// EMPIRICAL: a fit to the 129 words of the running PNO core 2 (the table itself is not tracked,
/// D128), largest error 0.012 dB (`tools/sty_string_release.py level`).
pub fn level(position: i32) -> f32 {
    let n = position.clamp(-64, 64) + 64;
    if n >= LEVEL_KNEE {
        return 1.0 - (128 - n) as f32 / LEVEL_LINEAR_SPAN;
    }
    let t = f64::from(n) / 128.0;
    let db = LEVEL_DB_POLY.iter().rev().fold(0.0, |acc, c| acc * t + c);
    10f64.powf(db / 20.0) as f32
}

/// The curve through `values` at table index `index`, rounded down.
///
/// VERIFIED (run, `tools/sty_string_release.py table`): every word of the table the ARM sends.
fn curve(values: [u8; 3], index: i32) -> i32 {
    let index = index.clamp(ANCHORS[0], ANCHORS[2]);
    let k = usize::from(index >= ANCHORS[1]);
    let (a, b) = (i32::from(values[k]), i32::from(values[k + 1]));
    let span = ANCHORS[k + 1] - ANCHORS[k];
    (a * span + (b - a) * (index - ANCHORS[k])).div_euclid(span)
}

/// Gain the drop ends at for Amp release `knob`; `a` is the level curve at the key minus 64 and
/// `offset` the release curve at the key minus its largest point.
fn target(a: i32, offset: i32, knob: u8) -> f32 {
    let x = (i32::from(knob.min(127)) - 64 + offset) as f32 / 128.0;
    let w = ((x - WEIGHT_CENTRE) * WEIGHT_SLOPE).clamp(-0.5, 0.5) + 0.5;
    // the DSP `FIX` rounds to nearest
    level((a as f32 + (64 - a) as f32 * w).round_ties_even() as i32)
}

/// What one voice needs of its sample's block.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Plan {
    a: i32,
    offset: i32,
    /// `c` per host sample.
    coeff: f32,
}

/// The second release gain of one voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceStringRelease {
    plan: Option<Plan>,
    gain: f32,
    /// Release knob `target` was computed for.
    knob: Option<u8>,
    target: f32,
}

impl Default for VoiceStringRelease {
    fn default() -> Self {
        Self {
            plan: None,
            gain: 1.0,
            knob: None,
            target: 1.0,
        }
    }
}

impl VoiceStringRelease {
    /// State of a new voice on table key `key` at host `rate`.
    pub fn new(release: &StringRelease, key: u8, rate: f32) -> Self {
        let index = i32::from(key) + KEY_INDEX_OFFSET;
        let max = i32::from(release.release.into_iter().max().unwrap_or(0));
        let pass = super::fw_env_settled::settled_decay_release_coeff(
            (curve(release.rate, index) - 64) as f32,
        );
        Self {
            plan: Some(Plan {
                a: curve(release.level, index) - 64,
                offset: curve(release.release, index) - max,
                coeff: pass.powf(FIRMWARE_FRAME_RATE_HZ as f32 / FRAMES_PER_PASS / rate),
            }),
            ..Self::default()
        }
    }

    /// Advances one host sample and returns the gain; 1 while the gate is open.
    #[inline]
    pub fn advance(&mut self, gate: bool, knob: u8) -> f32 {
        let Some(plan) = self.plan else {
            return 1.0;
        };
        if gate {
            self.gain = 1.0;
            return 1.0;
        }
        if self.knob != Some(knob) {
            self.knob = Some(knob);
            self.target = target(plan.a, plan.offset, knob);
        }
        self.gain = self.target + (self.gain - self.target) * plan.coeff;
        self.gain
    }

    /// Scales one `(left, right)` sample of the voice.
    #[inline]
    pub(super) fn apply(
        v: &mut SynthVoice,
        (l, r): (f32, Option<f32>),
        knob: u8,
    ) -> (f32, Option<f32>) {
        let g = v.string_release.advance(v.gate, knob);
        (l * g, r.map(|r| r * g))
    }
}

impl SynthLayer {
    /// State for a new voice: idle unless the switch is on and the layer plays a sample with the
    /// block.
    pub(super) fn string_release(&self, note: u8, octave: i8) -> VoiceStringRelease {
        let block = self
            .sample_sound
            .as_ref()
            .filter(|_| self.sample_string_release && self.osc_mode == SynthOscMode::Sample)
            .and_then(|s| s.style.as_ref()?.string_release);
        match block {
            Some(r) => VoiceStringRelease::new(&r, self.sample_key(note, octave), self.sample_rate),
            None => VoiceStringRelease::default(),
        }
    }

    /// The Amp release knob the target reads: the program's stored knob when the strip chain uses
    /// it, else the knob whose time is nearest to the layer's release.
    pub(super) fn string_release_knob(&self) -> u8 {
        if let Some(k) = self.active_knobs() {
            return k.amp.release;
        }
        let ms = self.release_sec * 1000.0;
        let at = ENV_RELEASE_MS_TABLE.partition_point(|&t| t < ms).min(127);
        let below = at.saturating_sub(1);
        let nearer_below = ms - ENV_RELEASE_MS_TABLE[below] < ENV_RELEASE_MS_TABLE[at] - ms;
        (if nearer_below { below } else { at }) as u8
    }

    /// [`Self::string_release_knob`] for the per-frame path, computed again only when one of its
    /// inputs changed: an edited release is a logarithmic search of the whole table.
    pub(super) fn string_release_knob_memo(&mut self) -> u8 {
        let key = (
            self.release_sec.to_bits(),
            self.loaded_env_secs.map(|l| l[2].to_bits()),
            self.strip_knobs
                .filter(|_| self.knob_laws)
                .map(|k| k.amp.release),
        );
        match self.release_knob_memo {
            Some((k, knob)) if k == key => knob,
            _ => {
                let knob = self.string_release_knob();
                self.release_knob_memo = Some((key, knob));
                knob
            }
        }
    }
}

/// Inputs of `string_release_knob`: release time, loaded release time, stored release knob.
pub(super) type ReleaseKnobKey = (u32, Option<u32>, Option<u8>);

#[cfg(test)]
#[path = "string_release_tests.rs"]
mod tests;

#[cfg(test)]
mod level_tests {
    use super::level;

    #[test]
    fn the_level_law_matches_the_dsp_words() {
        for (position, word) in [
            (-64, 0.001_988_55f32),
            (-32, 0.012_559_39),
            (0, 0.077_077_69),
            (4, 0.096_091_14),
            (7, 0.113_167_73),
            (25, 0.285_998_05),
            (32, 0.392_796_37),
            (49, 0.694_859_2),
            (63, 0.978_259_5),
            (64, 1.0),
        ] {
            let db = 20.0 * (level(position) / word).log10();
            assert!(db.abs() < 0.013, "{position}: {db} dB");
        }
        assert!((-63..=64).all(|p| level(p) > level(p - 1)), "monotone");
    }
}
