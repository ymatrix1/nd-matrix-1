//! The same signal through the oracle's and the native FX chain of a program with one sounding
//! source: the oracle's effects-off audio goes into the native rack of that layer, and the result
//! is compared with the oracle's effects-on audio (`docs/research/fx-same-input.md`).

use super::sounding_mask;
use nord_core::cbin::ProgramDecoded;
use nord_core::engine::Stage4Engine;
use nord_core::fx::FirmwareFx;

/// Mask bits of the organ (both layers share its effect block).
const ORGAN: u8 = 0b11;
/// Frames of silence each engine renders before the signal (**ASSUMED**: a second at 48 kHz).
const SETTLE_FRAMES: usize = 48_000;

/// The changes to the default `FirmwareFx` this harness can apply: the off-by-default switches of
/// `docs/research/fx-same-input.md` s4 by field name, and `no_<field>` to take a default away
/// (`no_clean_drive`: the `tanh` drive of before D1208; `no_delay_fb_filter`: before D1152;
/// `no_reverb_ring_words`: the captured reverb words; `no_chorus_ext40`: the f32 CHOR variation; `no_mod1_clock`: before D1314b; the others: before D1314 and D1314a). The names the D1314 ones had while off are still accepted and
/// change nothing. `pump_clock_kbd_restart` is not offered: it acts on a key
/// press and this harness sends none.
pub const FX_SWITCHES: [&str; 34] = [
    "mod1_unit_calls",
    "compressor_first",
    "no_pump_clock_law",
    "no_chorus_ext40",
    "no_delay_fb_filter",
    "no_reverb_ring_words",
    "no_delay_line",
    "delay_fb_type_words",
    "no_delay_ping_pong",
    "no_delay_loop_latency",
    "no_delay_loop_latency_units",
    "no_delay_swing",
    "to_rotary_no_drive",
    "no_clean_drive",
    "no_eq_comp_rate",
    "no_mod1_rate_morph",
    "no_eq_unit_calls",
    "no_eq_word_laws",
    "eq_synth_words",
    "no_compressor_call_rate",
    "delay_analog_fw",
    "no_spring_color",
    "no_mod1_clock",
    "no_mod_call_rate",
    "no_delay_fb_unit_rate",
    "no_delay_fb_ens",
    "no_delay_fb_space",
    "no_delay_fb_flam",
    "delay_bus_scale",
    "delay_ping_pong_analog",
    "no_delay_fb_vibe",
    "no_delay_fb_chorus",
    "no_compressor_response",
    "no_mod2_fw_rate",
];

/// The default ports with the changes of the comma separated `names` applied.
pub fn fx_with(names: &str) -> Result<FirmwareFx, String> {
    let mut fx = FirmwareFx::DEFAULT;
    for name in names.split(',').filter(|n| !n.is_empty()) {
        let flag = match name {
            // on by default now: saved commands that turn them on change nothing
            "pump_clock_law"
            | "delay_ping_pong"
            | "delay_swing"
            | "eq_word_laws"
            | "spring_color"
            | "mod1_clock"
            | "delay_loop_latency"
            | "delay_loop_latency_units"
            | "mod2_fw_rate"
            | "compressor_call_rate"
            | "chorus_ext40" => continue,
            "delay_fb_chorus" => continue,
            "delay_fb_vibe" => continue,
            "delay_fb_flam" => continue,
            "no_delay_fb_flam" => {
                fx.delay_fb_flam = false;
                continue;
            }
            "delay_fb_space" => continue,
            "delay_fb_ens" => continue,
            "delay_line" => continue,

            "mod1_unit_calls" => &mut fx.mod1_unit_calls,
            "compressor_first" => &mut fx.compressor_first,
            "no_pump_clock_law" => {
                fx.pump_clock_law = false;
                continue;
            }
            "compressor_response" => &mut fx.compressor_response,
            "no_chorus_ext40" => {
                fx.chorus_ext40 = false;
                continue;
            }
            "no_reverb_ring_words" => {
                fx.reverb_ring_words = false;
                continue;
            }
            "no_delay_fb_filter" => {
                fx.delay_fb_filter = false;
                continue;
            }
            "no_delay_line" => {
                fx.delay_line = false;
                continue;
            }
            "delay_fb_type_words" => &mut fx.delay_fb_type_words,
            "delay_bus_scale" => &mut fx.delay_bus_scale,
            "delay_ping_pong_analog" => &mut fx.delay_ping_pong_analog,
            "no_delay_ping_pong" => {
                fx.delay_ping_pong = false;
                continue;
            }
            "no_delay_swing" => {
                fx.delay_swing = false;
                continue;
            }
            "no_delay_loop_latency" => {
                fx.delay_loop_latency = false;
                continue;
            }
            "no_delay_loop_latency_units" => {
                fx.delay_loop_latency_units = false;
                continue;
            }
            "to_rotary_no_drive" => &mut fx.to_rotary_no_drive,
            "no_clean_drive" => {
                fx.clean_drive = false;
                continue;
            }
            "no_eq_comp_rate" => {
                fx.eq_comp_rate = false;
                continue;
            }
            "no_mod1_rate_morph" => {
                fx.mod1_rate_morph = false;
                continue;
            }
            "no_eq_unit_calls" => {
                fx.eq_unit_calls = false;
                continue;
            }
            "no_mod_call_rate" => {
                fx.mod_call_rate = false;
                continue;
            }
            "no_compressor_response" => {
                fx.compressor_response = false;
                continue;
            }
            "no_compressor_call_rate" => {
                fx.compressor_call_rate = false;
                continue;
            }
            "no_delay_fb_chorus" => {
                fx.delay_fb_chorus = false;
                continue;
            }
            "no_delay_fb_vibe" => {
                fx.delay_fb_vibe = false;
                continue;
            }
            "no_delay_fb_space" => {
                fx.delay_fb_space = false;
                continue;
            }
            "no_delay_fb_ens" => {
                fx.delay_fb_ens = false;
                continue;
            }
            "no_delay_fb_unit_rate" => {
                fx.delay_fb_unit_rate = false;
                continue;
            }
            "eq_comp_rate" => &mut fx.eq_comp_rate,
            "mod1_rate_morph" => &mut fx.mod1_rate_morph,
            "eq_unit_calls" => &mut fx.eq_unit_calls,
            "no_eq_word_laws" => {
                fx.eq_word_laws = false;
                continue;
            }
            "eq_synth_words" => &mut fx.eq_synth_words,
            "delay_analog_fw" => &mut fx.delay_analog_fw,
            "no_delay_analog_fw" => {
                fx.delay_analog_fw = false;
                continue;
            }
            "no_spring_color" => {
                fx.spring_color = false;
                continue;
            }
            "no_mod1_clock" => {
                fx.mod1_clock = false;
                continue;
            }
            "mod_call_rate" => &mut fx.mod_call_rate,
            "no_mod2_fw_rate" => {
                fx.mod2_fw_rate = false;
                continue;
            }
            "delay_fb_unit_rate" => &mut fx.delay_fb_unit_rate,
            "reverb_piano_routine" => &mut fx.reverb_piano_routine,
            "no_reverb_piano_routine" => {
                fx.reverb_piano_routine = false;
                continue;
            }
            _ => return Err(format!("unknown FX switch {name:?}")),
        };
        *flag = true;
    }
    Ok(fx)
}

/// The rack index of the one source that sounds, `None` with no source or more than one.
pub fn single_source(p: &ProgramDecoded) -> Option<usize> {
    let mask = sounding_mask(p);
    if mask & ORGAN != 0 {
        return (mask & !ORGAN == 0).then_some(usize::from(mask & 1 == 0));
    }
    (mask.count_ones() == 1).then(|| mask.trailing_zeros() as usize)
}

/// `input` (frames at the oracle's scale) through the racks and mix of `wet`, returned at the
/// oracle's scale. `dry` is the same program with its effects off: its gain from rack input to
/// output, measured on `input`, places the signal where the native source would feed the rack.
/// `offset_db` is how much louder the native output is than the oracle's on matched sources.
pub fn transfer(
    dry: &mut Stage4Engine,
    wet: &mut Stage4Engine,
    layer: usize,
    input: &[[f32; 2]],
    offset_db: f32,
) -> Result<Vec<[f32; 2]>, String> {
    // the mix ramps its gains in from the engine start: let both engines settle on silence
    let silence = vec![[0.0f32; 2]; SETTLE_FRAMES];
    let mut settled = vec![[0.0f32; 4]; SETTLE_FRAMES];
    dry.render_layer_input(layer, &silence, &mut settled);
    wet.render_layer_input(layer, &silence, &mut settled);
    let mut out = vec![[0.0f32; 4]; input.len()];
    dry.render_layer_input(layer, input, &mut out);
    let power = |x: f32| f64::from(x) * f64::from(x);
    let sent: f64 = input.iter().map(|f| power(f[0]) + power(f[1])).sum();
    let got: f64 = out.iter().map(|f| power(f[0]) + power(f[1])).sum();
    if sent <= 0.0 || got <= 0.0 {
        return Err("the dry rack and mix give silence".into());
    }
    let gain = (got / sent).sqrt() as f32;
    let offset = 10f32.powf(offset_db / 20.0);
    let feed: Vec<[f32; 2]> = input
        .iter()
        .map(|f| [f[0] * offset / gain, f[1] * offset / gain])
        .collect();
    wet.render_layer_input(layer, &feed, &mut out);
    Ok(out.iter().map(|f| [f[0] / offset, f[1] / offset]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_that_needs_a_key_press_is_refused() {
        assert!(fx_with("pump_clock_kbd_restart").is_err());
        assert!(fx_with("pump_clock_law").is_ok());
        let off = fx_with("no_delay_line,no_delay_analog_fw").unwrap();
        assert!(!off.delay_line && !off.delay_analog_fw);
        assert!(
            fx_with("reverb_piano_routine")
                .unwrap()
                .reverb_piano_routine
        );
        assert!(
            !fx_with("no_reverb_piano_routine")
                .unwrap()
                .reverb_piano_routine
        );
    }

    #[test]
    fn the_delay_comparison_switches_set_their_field_and_nothing_else() {
        let fx = fx_with("delay_bus_scale,delay_ping_pong_analog").unwrap();
        assert!(fx.delay_bus_scale && fx.delay_ping_pong_analog);
        let mut back = fx;
        back.delay_bus_scale = false;
        back.delay_ping_pong_analog = false;
        assert!(back == FirmwareFx::DEFAULT);
    }

    fn input() -> Vec<[f32; 2]> {
        (0..8000)
            .map(|i| [(i as f32 * 0.07).sin() * 0.05; 2])
            .collect()
    }

    /// RMS of the second half, past the delay of the path.
    fn level(x: &[[f32; 2]]) -> f64 {
        let tail = &x[x.len() / 2..];
        let sum: f64 = tail.iter().map(|f| f64::from(f[0]) * f64::from(f[0])).sum();
        (sum / tail.len() as f64).sqrt()
    }

    /// A new engine without its default reverb, whose long tail would still be building up.
    fn engine() -> Stage4Engine {
        let mut e = Stage4Engine::new(48_000.0);
        e.fx_chains[4].reverb_mix = 0.0;
        e
    }

    #[test]
    fn a_rack_with_nothing_on_returns_the_input_level_at_any_offset() {
        for offset in [0.0, 10.55] {
            let out = transfer(&mut engine(), &mut engine(), 4, &input(), offset).unwrap();
            let ratio = level(&out) / level(&input());
            assert!((ratio - 1.0).abs() < 0.02, "{offset}: {ratio}");
        }
    }

    #[test]
    fn an_effect_in_the_wet_rack_changes_the_result_and_silence_is_an_error() {
        let plain = transfer(&mut engine(), &mut engine(), 4, &input(), 0.0).unwrap();
        let mut wet = engine();
        wet.fx_chains[4].reverb_mix = 0.8;
        let out = transfer(&mut engine(), &mut wet, 4, &input(), 0.0).unwrap();
        assert!(out
            .iter()
            .zip(&plain)
            .any(|(a, b)| (a[0] - b[0]).abs() > 1e-3));
        let silent = vec![[0.0; 2]; 64];
        assert!(transfer(&mut engine(), &mut engine(), 4, &silent, 0.0).is_err());
    }

    #[test]
    fn every_listed_switch_turns_one_default_off_flag_on() {
        for name in FX_SWITCHES {
            assert_ne!(fx_with(name).unwrap(), FirmwareFx::DEFAULT, "{name}");
        }
        assert_eq!(fx_with("").unwrap(), FirmwareFx::DEFAULT);
        assert!(fx_with("nope").is_err());
    }

    #[test]
    fn the_names_of_switches_that_are_now_on_by_default_still_parse() {
        let old = "pump_clock_law,delay_ping_pong,delay_swing,eq_word_laws,spring_color,mod1_clock,delay_loop_latency,delay_loop_latency_units,mod2_fw_rate,delay_line";
        assert_eq!(fx_with(old).unwrap(), FirmwareFx::DEFAULT);
    }

    #[test]
    fn one_source_is_one_organ_pair_or_one_other_layer() {
        let with = |mask| {
            let mut p = ProgramDecoded::default();
            p.global.section_enable_i = 0;
            p.global.scene_1_mask = mask;
            single_source(&p)
        };
        assert_eq!(with(0b000_0001), Some(0));
        assert_eq!(with(0b000_0010), Some(1));
        assert_eq!(with(0b000_0011), Some(0));
        assert_eq!(with(0b001_0000), Some(4));
        assert_eq!(with(0b001_0001), None);
        assert_eq!(with(0b011_0000), None);
    }
}
