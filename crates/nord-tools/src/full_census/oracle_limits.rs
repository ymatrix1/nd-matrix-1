//! The program settings the census oracle cannot render, so that a gap on such a row is not read
//! as an engine gap (`docs/research/census-worst-programs-1224.md`).

use super::{blocks, layer_on};
use nord_core::cbin::{FxDecoded, ProgramDecoded};

/// EMPIRICAL: `Amp` mode "To Rotary" (`amp_type_new & 15`). The piano oracle configuration loads
/// no rotary, and `Rotor Clav` and `Rotor EP` are silent there with only this block on.
const TO_ROTARY: u8 = 7;
/// EMPIRICAL: a `Delay` mix at the top mutes the dry signal (`(2 - v / 64)^2`), so the oracle
/// renders no echo where PRU0, which moves the delay memory of piano and synth units
/// (`fx-delay-pru.md`), does not run: the piano bus tap configuration, or `NS4_LLE_PRU_DELAY=0`
/// (`lle_census_metrics.py` drops the flag where the path ran).
const FULL_WET: f32 = 126.5 / 127.0;

fn any_on(
    mask: u8,
    p: &[&FxDecoded; 6],
    range: std::ops::Range<usize>,
    f: fn(&FxDecoded) -> bool,
) -> bool {
    range.into_iter().any(|i| layer_on(mask, i) && f(p[i]))
}

/// The oracle limits of `p`'s sounding layers under `mask` (empty when none applies):
///
/// - `piano_to_rotary`: a piano layer goes To Rotary and the program has no other engine.
/// - `delay_full_wet`: a layer's delay is fully wet.
/// - `synth_amp_model`: a synth unit runs an Amp Sim (modes 1..=6). With `NS4_LLE_FX_FIR=0`
///   the oracle leaves the older half of the synth cabinet's taps out (`lle_census_metrics.py`
///   drops the flag when the oracle ran with the FIR, its default).
pub fn oracle_limits(p: &mut ProgramDecoded, mask: u8) -> Vec<&'static str> {
    let b: [&FxDecoded; 6] = blocks(p).map(|f| &*f);
    let piano_only = mask & !0b1100 == 0;
    let mut out = Vec::new();
    if piano_only
        && any_on(mask, &b, 1..3, |f| {
            f.amp_enabled && f.amp_mode() == TO_ROTARY
        })
    {
        out.push("piano_to_rotary");
    }
    // a mixed program is compared without its piano, so the piano blocks do not count there
    let compared = if piano_only { mask } else { mask & !0b1100 };
    if any_on(compared, &b, 0..6, |f| {
        f.delay_enabled && f.delay_mix >= FULL_WET
    }) {
        out.push("delay_full_wet");
    }
    if any_on(mask, &b, 3..6, |f| {
        f.amp_enabled && (1..=6).contains(&f.amp_mode())
    }) {
        out.push("synth_amp_model");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_limit_is_named_only_for_a_sounding_layer() {
        let mut p = ProgramDecoded::default();
        for f in blocks(&mut p) {
            f.amp_enabled = false;
            f.delay_enabled = false;
        }
        p.piano.fx_a.amp_enabled = true;
        p.piano.fx_a.amp_type_new = 135;
        p.synth.fx_a.amp_enabled = true;
        p.synth.fx_a.amp_type_new = 50;
        p.synth.fx_b.delay_enabled = true;
        p.synth.fx_b.delay_mix = 1.0;
        // piano A alone
        assert_eq!(oracle_limits(&mut p, 1 << 2), ["piano_to_rotary"]);
        // synth A and B
        assert_eq!(
            oracle_limits(&mut p, 0b11 << 4),
            ["delay_full_wet", "synth_amp_model"]
        );
        // with a second engine the piano is not compared at all
        assert_eq!(oracle_limits(&mut p, 1 << 2 | 1 << 4), ["synth_amp_model"]);
        // the delay of a muted piano is not compared
        p.piano.fx_a.delay_enabled = true;
        p.piano.fx_a.delay_mix = 1.0;
        p.synth.fx_b.delay_enabled = false;
        assert_eq!(oracle_limits(&mut p, 1 << 2 | 1 << 4), ["synth_amp_model"]);
        p.synth.fx_b.delay_enabled = true;
        // an EQ-only Amp block and a half-wet delay are rendered
        p.synth.fx_a.amp_type_new = 0;
        p.synth.fx_b.delay_mix = 0.5;
        assert!(oracle_limits(&mut p, 0b11 << 4).is_empty());
    }
}
