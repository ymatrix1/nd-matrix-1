//! The opt-in firmware FX pass rate (D1520, `docs/research/fx-synth-input-rate.md`).
//!
//! By default one FX pass runs per two tone passes and every input of the FX cores is reduced 2:1.
//! The firmware runs one FX pass per tone pass: the whole voice bus of the pass (4 stereo frames at
//! twice the frame rate), both organ frames and both SMP units of a ring half, and the 4 output
//! frames of the core are at twice the frame rate.
//!
//! * EMPIRICAL: the call rate ([`docs/research/fx-unit-rates.md`]) and the core passing all 4
//!   frames of a voice bus to its 4 output frames (one run of `tools/fx_input_path.py synth` on the
//!   v1.66 FX core 1 image: 8 distinct words in, the same ratios out; no test asserts it).
//! * ASSUMED: the timing between the cores (the newest tone pass, one tick behind) and the 2:1 step
//!   of the output (`audio_bus_node::halve_output`).

use super::organ;

/// Environment switch of the firmware FX pass rate (`1`, `true` or `on`); firmware routing only.
/// Unset, the wiring and its digests are unchanged.
pub const FX_FW_RATE_ENV: &str = "NS4_LLE_FX_FW_RATE";

/// Whether a value of [`FX_FW_RATE_ENV`] turns the rate on.
pub fn enabled(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "on")
    )
}

/// The words FX receives at the firmware rate: the `newest` transmit half, with the voice buses of
/// the half that last moved them and, for the organ strip, the organ words of the half that last
/// moved those (the two ping-pong on their own).
pub fn one_pass(newest: &[u32], voice: &[u32], organ: Option<&[u32]>) -> Vec<u32> {
    let mut out = newest.to_vec();
    let voice_words = super::voice::words();
    for (word, &v) in out.iter_mut().zip(voice).take(voice_words) {
        *word = v;
    }
    if let Some(half) = organ {
        organ::one_pass(&mut out, half);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_listed_values_turn_the_rate_on() {
        for on in ["1", "true", " ON "] {
            assert!(enabled(Some(on)), "{on}");
        }
        for off in [None, Some(""), Some("0"), Some("yes")] {
            assert!(!enabled(off), "{off:?}");
        }
    }

    #[test]
    fn one_pass_takes_the_whole_voice_bus_and_both_organ_frames_without_reducing_them() {
        let half = |n: u32| (0..80).map(|k| 100 * n + k).collect::<Vec<u32>>();
        let out = one_pass(&half(1), &half(2), Some(&half(3)));
        assert_eq!(out[..48], half(2)[..48], "voice words, all samples");
        assert_eq!(out[48..56], half(3)[48..56], "organ words of one pass");
        assert_eq!(out[56..], half(1)[56..], "the rest of the newest half");
        assert_eq!(one_pass(&half(1), &half(2), None)[48..], half(1)[48..]);
    }
}
