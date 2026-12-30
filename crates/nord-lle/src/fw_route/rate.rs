//! The firmware FX pass rate (default since D1520's follow-up; `docs/research/fx-synth-input-rate.md`,
//! `docs/research/lle-fx-defaults.md`).
//!
//! The firmware runs one FX pass per tone pass: the whole voice bus of the pass (4 stereo frames at
//! twice the frame rate), both organ frames and both SMP units of a ring half, and the 4 output
//! frames of the core are at twice the frame rate. The former harness wiring ran one FX pass per two
//! tone passes with every FX input reduced 2:1; `NS4_LLE_FX_FW_RATE=0` still selects it.
//!
//! * EMPIRICAL: the call rate ([`docs/research/fx-unit-rates.md`]) and the core passing all 4
//!   frames of a voice bus to its 4 output frames (one run of `tools/fx_input_path.py synth` on the
//!   v1.66 FX core 1 image: 8 distinct words in, the same ratios out; no test asserts it).
//! * ASSUMED: the timing between the cores (the newest tone pass, one tick behind) and the 2:1 step
//!   of the output (`audio_bus_node::halve_output`).

use super::organ;

/// Environment switch of the FX pass rate, firmware routing only. Unset, the firmware's rate;
/// `0`, `false` or `off` selects the former half rate.
pub const FX_FW_RATE_ENV: &str = "NS4_LLE_FX_FW_RATE";

/// Whether the FX cores run at the firmware rate for a value of [`FX_FW_RATE_ENV`]: on unless
/// it names an opt-out.
pub fn enabled(value: Option<&str>) -> bool {
    !matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("0" | "false" | "off")
    )
}

/// Whether a value of [`FX_FW_RATE_ENV`] asks for the firmware rate by name, for `lle_golden`,
/// whose pins keep the half rate unless asked.
pub fn requested(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "on")
    )
}

/// The words FX receives at the firmware rate: the `newest` transmit half, with the voice buses of
/// the half that last moved them and, for the organ strip, the organ words of the half that last
/// moved those (the two ping-pong on their own). Replaces the content of `out`.
pub fn one_pass(newest: &[u32], voice: &[u32], organ: Option<&[u32]>, out: &mut Vec<u32>) {
    out.clear();
    out.extend_from_slice(newest);
    let voice_words = super::voice::words();
    for (word, &v) in out.iter_mut().zip(voice).take(voice_words) {
        *word = v;
    }
    if let Some(half) = organ {
        organ::one_pass(out, half);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_on_unless_opted_out() {
        for on in [None, Some("1"), Some("true"), Some(" ON "), Some("")] {
            assert!(enabled(on), "{on:?}");
        }
        for off in ["0", "false", " Off "] {
            assert!(!enabled(Some(off)), "{off:?}");
            assert!(!requested(Some(off)), "{off:?}");
        }
        assert!(requested(Some("1")) && requested(Some(" ON ")) && !requested(None));
        // an empty or unknown value does not move the golden pins
        assert!(!requested(Some("")) && !requested(Some("yes")));
    }

    #[test]
    fn one_pass_takes_the_whole_voice_bus_and_both_organ_frames_without_reducing_them() {
        let half = |n: u32| (0..80).map(|k| 100 * n + k).collect::<Vec<u32>>();
        let mut out = vec![7; 200];
        one_pass(&half(1), &half(2), Some(&half(3)), &mut out);
        assert_eq!(out[..48], half(2)[..48], "voice words, all samples");
        assert_eq!(out[48..56], half(3)[48..56], "organ words of one pass");
        assert_eq!(out[56..], half(1)[56..], "the rest of the newest half");
        one_pass(&half(1), &half(2), None, &mut out);
        assert_eq!(out[48..], half(1)[48..]);
    }
}
