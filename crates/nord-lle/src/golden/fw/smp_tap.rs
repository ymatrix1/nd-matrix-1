//! Which DM pair the SMP chip of a piano scenario is read at (`docs/research/smp-iir-accelerator.md`).

use super::env::smp_no_bus_tap_from_env;
use super::SMP_BUS_TAP;
use crate::load::{opt_in_value, IIR_ACCEL_ENV};
use nord_sharc::runner::live_bus::BusTap;

/// Env var naming the tap by hand: `ADDR[,f]`, hex address, `f` for float words.
pub const SMP_TAP_ENV: &str = "NS4_LLE_SMP_TAP";

/// Layer A's filtered stereo pair: the output words of the IIR accelerator's first two channels.
/// VERIFIED: the SMP data image descriptors name `0xB2053` and `0xB2054` as the outputs of the
/// channels whose coefficient buffers are `0xB2073` and `0xB20C7` (layer 0, both copies);
/// the words are floats. Checked by the descriptor table of `docs/research/smp-iir-accelerator.md`
/// s2 and by the relative error of s5 (`tools/smp_iir_compare.py --rel`), which holds only on
/// this pair.
/// Checked by `src/fw_values_dsp_tests.rs` (the two addresses; that the words are floats is from the run).
pub const SMP_FILTER_TAP: BusTap = BusTap {
    addr: 0xB_2053,
    float: true,
};

/// Parses `ADDR[,f]`.
pub fn parse_tap(v: &str) -> Option<BusTap> {
    let mut it = v.split(',').map(str::trim);
    let addr = it.next()?.trim_start_matches("0x");
    let addr = u32::from_str_radix(addr, 16).ok()?;
    let mode = it.next();
    if it.next().is_some() {
        return None;
    }
    BusTap::parse(addr, mode).ok().flatten()
}

/// Rejects a `NS4_LLE_SMP_TAP` value that would otherwise be ignored.
pub fn check_tap_value(v: Option<&str>) -> Result<(), String> {
    match v {
        Some(v) if parse_tap(v).is_none() => Err(format!(
            "{SMP_TAP_ENV}={v:?}: want ADDR[,f] with a non-zero hex address"
        )),
        _ => Ok(()),
    }
}

fn pick(no_tap: bool, by_hand: Option<BusTap>, iir: bool) -> Option<BusTap> {
    if no_tap {
        return None;
    }
    by_hand.or((!iir).then_some(SMP_BUS_TAP))
}

/// The tap of this process: none with `NS4_LLE_SMP_NO_BUS_TAP`, else `NS4_LLE_SMP_TAP`, else none
/// when the accelerator runs (`NS4_LLE_IIR_ACCEL`): the post stage ring is then read as the
/// firmware fills it. Without the accelerator, the voice bus stand-in.
///
/// EMPIRICAL (runs on local images, `docs/research/smp-gate-job.md` s7; no test or tool repeats
/// the comparison): a post stage gate crossfades the
/// layer between the accelerator's input (1.0) and its output (0.0), so without the accelerator a
/// closed gate reads a buffer nothing fills. With it, the ring equals `SMP_FILTER_TAP` to a
/// residual of -114 dB at gain 1.0000 (`Classic Wah Clav`).
pub fn smp_tap_from_env() -> Option<BusTap> {
    let var = |k| std::env::var(k).ok();
    pick(
        smp_no_bus_tap_from_env(),
        var(SMP_TAP_ENV).as_deref().and_then(parse_tap),
        opt_in_value(var(IIR_ACCEL_ENV).as_deref()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_tap_parses_hex_and_the_float_flag() {
        assert_eq!(parse_tap("0xB2053,f"), Some(SMP_FILTER_TAP));
        assert_eq!(parse_tap("9404E"), Some(SMP_BUS_TAP));
        assert_eq!(parse_tap("zz"), None);
        assert_eq!(parse_tap("9404E,q"), None);
    }

    #[test]
    fn a_tap_that_does_not_parse_is_an_error() {
        assert_eq!(check_tap_value(None), Ok(()));
        assert_eq!(check_tap_value(Some("B2033,f")), Ok(()));
        for bad in ["zz", "0", "9404E,q", "B2033,f,typo"] {
            assert!(check_tap_value(Some(bad))
                .unwrap_err()
                .contains(SMP_TAP_ENV));
        }
    }

    #[test]
    fn the_accelerator_removes_the_bus_tap_stand_in() {
        assert_eq!(pick(false, None, false), Some(SMP_BUS_TAP));
        assert_eq!(pick(false, None, true), None, "the ring is read");
        assert_eq!(
            pick(false, Some(SMP_FILTER_TAP), true),
            Some(SMP_FILTER_TAP),
            "a hand tap wins"
        );
        assert_eq!(pick(true, None, true), None);
    }
}
