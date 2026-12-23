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
/// the words are floats.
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
    BusTap::parse(addr, mode).ok().flatten()
}

fn pick(no_tap: bool, by_hand: Option<BusTap>, iir: bool) -> Option<BusTap> {
    (!no_tap).then(|| by_hand.unwrap_or(if iir { SMP_FILTER_TAP } else { SMP_BUS_TAP }))
}

/// The tap of this process: none with `NS4_LLE_SMP_NO_BUS_TAP`, else `NS4_LLE_SMP_TAP`, else the
/// filtered pair when the accelerator runs (`NS4_LLE_IIR_ACCEL`), else the voice bus.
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
    fn the_accelerator_moves_the_default_tap_behind_the_filter() {
        assert_eq!(pick(false, None, false), Some(SMP_BUS_TAP));
        assert_eq!(pick(false, None, true), Some(SMP_FILTER_TAP));
        assert_eq!(
            pick(false, Some(SMP_BUS_TAP), true),
            Some(SMP_BUS_TAP),
            "a hand tap wins"
        );
        assert_eq!(pick(true, None, true), None);
    }
}
