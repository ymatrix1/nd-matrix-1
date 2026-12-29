//! Maps the stored arpeggiator mode fields of a decoded Synth layer (`SynthArpDecoded`) onto the
//! real-time `SynthLayer`, so a Poly or Gate program loads in its mode.
//!
//! The hardware keeps the mode (Arp / Poly / Gate) and the direction even while the RUN switch is
//! off; the engine's single `ArpMode` cannot (`Off` means "not running"), so a layer whose RUN
//! bit is off loads as `Off` exactly as before.

use crate::cbin::SynthLayerDecoded;
use crate::synth::arp_rate::arp_bpm_from_raw;
use crate::synth::{ArpMode, ClockDivision, SynthLayer};

/// Number of Master Clock subdivisions the Rate dial selects (`1/2` .. `1/32`, with triplets).
///
/// EMPIRICAL: the ARM has nine Master Clock grids (`docs/research/data/arp-grid-steps.csv`) and
/// picks entry `floor(9 * raw / 128)` (raw 90 and 96 give entry 6, `arp-fw-vs-native.md` s2, one
/// program; the formula over the other raws is EMPIRICAL, `ns4decode.interpretArpRate`).
pub(crate) const CLOCK_DIVISIONS: usize = 9;

/// Engine arpeggiator mode of a stored layer (`Off` while RUN is off).
pub fn engine_arp_mode(dec: &SynthLayerDecoded) -> ArpMode {
    if !dec.arp_enabled {
        return ArpMode::Off;
    }
    match dec.arp.mode {
        1 => ArpMode::Poly,
        2 => ArpMode::Gate,
        _ => match dec.arp.direction {
            1 => ArpMode::Down,
            2 => ArpMode::UpDown,
            3 => ArpMode::Random,
            _ => ArpMode::Up,
        },
    }
}

/// The stored rate raw value (`0..=127`; the Master Clock subdivision is stored in the same
/// field). It is the decoded raw while `arp_bpm` still is its tempo, else the dial position nearest
/// to an edited `arp_bpm`.
fn rate_raw(dec: &SynthLayerDecoded) -> usize {
    dec.packed_arp_rate() as usize
}

/// Applies mode, direction, zig zag, Master Clock sync, KB sync and range to `synth`.
pub fn apply_arp_modes(synth: &mut SynthLayer, dec: &SynthLayerDecoded) {
    synth.arp_mode = engine_arp_mode(dec);
    synth.arp_direction = dec.arp.direction;
    let perf = &mut synth.perf;
    perf.zigzag = dec.arp.zigzag;
    perf.kb_sync = dec.arp.kb_sync;
    perf.arp_clock_sync = dec.arp.mst_clk;
    if dec.arp.mst_clk {
        perf.arp_division =
            ClockDivision::from_index((CLOCK_DIVISIONS * rate_raw(dec) / 128) as i32);
    }
    if dec.arp.mode == 2 {
        // Gate mode: the RANGE value is the envelope hardness.
        perf.gate_env = dec.arp.gate_env();
    } else {
        let thirds = synth.range_thirds_of(dec.arp.range) as u8;
        synth.arp_range_raw = dec.arp.range;
        synth.arp_octave_range = 1 + thirds / 3;
        synth.perf.range_extra_thirds = thirds % 3;
    }
}

/// The smallest stored rate raw value whose Master Clock subdivision is `idx` (`0..9`).
fn rate_raw_for_division(idx: usize) -> usize {
    (idx * 128).div_ceil(CLOCK_DIVISIONS)
}

/// Inverse of [`apply_arp_modes`] (and of `arp_rate_bpm`): writes the engine's arpeggiator state
/// into `dec`. RANGE is the raw value that plays (`SynthLayer::panel_range_raw`). A stored Rate
/// that still projects onto the engine's division stays (the raw spreads over 9 divisions). Only
/// an edit changes bits.
pub fn invert_arp_modes(synth: &SynthLayer, dec: &mut SynthLayerDecoded) {
    let perf = &synth.perf;
    dec.arp_enabled = synth.arp_mode != ArpMode::Off;
    if engine_arp_mode(dec) != synth.arp_mode {
        dec.arp.mode = match synth.arp_mode {
            ArpMode::Poly => 1,
            ArpMode::Gate => 2,
            ArpMode::Up | ArpMode::Down | ArpMode::UpDown | ArpMode::Random => 0,
            ArpMode::Off => dec.arp.mode,
        };
    }
    // An Arp mode carries its direction; Poly, Gate and a stopped arpeggiator keep the panel's.
    dec.arp.direction = match synth.arp_mode {
        ArpMode::Up => 0,
        ArpMode::Down => 1,
        ArpMode::UpDown => 2,
        ArpMode::Random => 3,
        ArpMode::Poly | ArpMode::Gate | ArpMode::Off => synth.arp_direction,
    };
    dec.arp.zigzag = perf.zigzag;
    dec.arp.kb_sync = perf.kb_sync;
    dec.arp.mst_clk = perf.arp_clock_sync;
    if dec.arp.mode == 2 {
        if dec.arp.gate_env() != perf.gate_env {
            dec.arp.range = (perf.gate_env.clamp(0.0, 1.0) * 127.0).round() as u8;
        }
    } else {
        // The walk and the ARM laws play the raw value itself, so two values of one panel step
        // differ: store the one that plays.
        dec.arp.range = synth.panel_range_raw().round() as u8;
    }
    let division = usize::from(perf.arp_division.index()).min(CLOCK_DIVISIONS - 1);
    if dec.arp.mst_clk && CLOCK_DIVISIONS * rate_raw(dec) / 128 != division {
        let raw = rate_raw_for_division(division);
        dec.arp_rate_raw = raw as u8;
        dec.arp_bpm = arp_bpm_from_raw(raw as u32);
    } else {
        dec.arp_bpm = synth.arp_rate_bpm;
    }
}

/// Copies the arpeggiator fields of `inv` into `dec` where the engine value of `s` differs from
/// the reference `rf` (what the base produces); see `synth_params_export`.
pub fn sync_arp_modes(
    rf: &SynthLayer,
    s: &SynthLayer,
    inv: &SynthLayerDecoded,
    dec: &mut SynthLayerDecoded,
) {
    use crate::synth_params_export::sync;
    sync!(dec, inv, rf, s;
        arp_enabled => arp_mode, arp.mode => arp_mode, arp.direction => arp_mode,
        arp.direction => arp_direction,
        arp.zigzag => perf.zigzag, arp.kb_sync => perf.kb_sync, arp.mst_clk => perf.arp_clock_sync,
        arp.range => perf.gate_env, arp.range => arp_octave_range,
        arp.range => perf.range_extra_thirds, arp.range => arp_range_raw,
        arp_bpm => arp_rate_bpm, arp_bpm => perf.arp_division,
        arp_rate_raw => arp_rate_bpm, arp_rate_raw => perf.arp_division,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbin::synth_arp::SynthArpDecoded;

    fn layer(arp: SynthArpDecoded, run: bool) -> SynthLayerDecoded {
        SynthLayerDecoded {
            arp_enabled: run,
            arp,
            ..Default::default()
        }
    }

    fn applied(dec: &SynthLayerDecoded) -> SynthLayer {
        let mut s = SynthLayer::new(48_000.0);
        apply_arp_modes(&mut s, dec);
        s
    }

    #[test]
    fn mode_and_direction_pick_the_engine_mode_only_while_running() {
        let with = |mode, direction| SynthArpDecoded {
            mode,
            direction,
            ..Default::default()
        };
        assert_eq!(engine_arp_mode(&layer(with(0, 0), true)), ArpMode::Up);
        assert_eq!(engine_arp_mode(&layer(with(0, 1), true)), ArpMode::Down);
        assert_eq!(engine_arp_mode(&layer(with(0, 2), true)), ArpMode::UpDown);
        assert_eq!(engine_arp_mode(&layer(with(0, 3), true)), ArpMode::Random);
        // Poly and Gate ignore the direction.
        assert_eq!(engine_arp_mode(&layer(with(1, 3), true)), ArpMode::Poly);
        assert_eq!(engine_arp_mode(&layer(with(2, 3), true)), ArpMode::Gate);
        // RUN off: nothing plays, whatever the stored mode.
        assert_eq!(engine_arp_mode(&layer(with(2, 3), false)), ArpMode::Off);
    }

    #[test]
    fn a_gate_program_survives_pack_unpack_and_loads_in_gate_mode() {
        use crate::cbin::synth_preset::SynthPresetDecoded;
        let mut preset = SynthPresetDecoded::default();
        preset.layer_c.arp_enabled = true;
        preset.layer_c.arp = SynthArpDecoded {
            mode: 2,
            direction: 1,
            zigzag: false,
            mst_clk: true,
            kb_sync: true,
            range: 100,
        };
        let bytes = preset.pack().unwrap();
        let back = SynthPresetDecoded::unpack(&bytes).unwrap();
        assert_eq!(back.layer_c.arp, preset.layer_c.arp);
        assert_eq!(back.layer_a.arp, SynthArpDecoded::default());
        assert_eq!(back.pack().unwrap(), bytes, "lossless round trip");

        let s = applied(&back.layer_c);
        assert_eq!(s.arp_mode, ArpMode::Gate);
        assert!(s.perf.kb_sync && s.perf.arp_clock_sync);
        assert!((s.perf.gate_env - 100.0 / 127.0).abs() < 1e-6);
        assert_eq!(applied(&back.layer_a).arp_mode, ArpMode::Off);
    }

    #[test]
    fn a_poly_program_loads_in_poly_mode_and_renders_sound() {
        let dec = layer(
            SynthArpDecoded {
                mode: 1,
                ..Default::default()
            },
            true,
        );
        let mut s = applied(&dec);
        assert_eq!(s.arp_mode, ArpMode::Poly);
        assert_eq!(s.arp_direction, dec.arp.direction, "Poly walks it");
        s.arp_rate_bpm = 480.0;
        for note in [60, 64, 67] {
            s.note_on(note, 100);
        }
        let energy: f32 = (0..6_000)
            .map(|_| {
                let [l, r] = s.render_frame();
                l * l + r * r
            })
            .sum();
        assert!(
            energy > 0.01,
            "the Poly arpeggiator must sound, got {energy}"
        );
    }

    #[test]
    fn zigzag_kb_sync_and_master_clock_are_applied() {
        let s = applied(&layer(
            SynthArpDecoded {
                zigzag: true,
                kb_sync: true,
                mst_clk: true,
                ..Default::default()
            },
            true,
        ));
        assert!(s.perf.zigzag && s.perf.kb_sync && s.perf.arp_clock_sync);
        let plain = applied(&layer(SynthArpDecoded::default(), true));
        assert!(!plain.perf.zigzag && !plain.perf.kb_sync && !plain.perf.arp_clock_sync);
    }

    #[test]
    fn master_clock_rate_selects_the_subdivision() {
        // The subdivision is floor(9 * raw / 128) of the stored Rate value.
        let div = |raw: usize| {
            let dec = SynthLayerDecoded {
                arp_bpm: arp_bpm_from_raw(raw as u32),
                arp_rate_raw: raw as u8,
                ..layer(
                    SynthArpDecoded {
                        mst_clk: true,
                        ..Default::default()
                    },
                    true,
                )
            };
            applied(&dec).perf.arp_division
        };
        assert_eq!(div(0), ClockDivision::Half);
        assert_eq!(div(67), ClockDivision::Eighth); // the most common factory value
        assert_eq!(div(127), ClockDivision::ThirtySecond);
    }

    #[test]
    fn master_clock_keeps_a_duplicate_dial_value_and_its_subdivision() {
        // Raw 29 is the second 78 BPM entry of the firmware table; Master Clock stores the
        // subdivision floor(9 * 29 / 128) = 2 (Quarter) there, and an unedited layer inverts to
        // the same raw, not to raw 28 (subdivision 1).
        let dec = SynthLayerDecoded {
            arp_bpm: arp_bpm_from_raw(29),
            arp_rate_raw: 29,
            ..layer(
                SynthArpDecoded {
                    mst_clk: true,
                    ..Default::default()
                },
                true,
            )
        };
        let mut s = applied(&dec);
        s.arp_rate_bpm = dec.arp_bpm; // `apply_params` copies the tempo too
        assert_eq!(s.perf.arp_division, ClockDivision::Quarter);
        let mut back = dec.clone();
        invert_arp_modes(&s, &mut back);
        assert_eq!(back.arp_rate_raw, 29);
        assert_eq!(back.packed_arp_rate(), 29);
    }

    #[test]
    fn range_sets_octaves_and_thirds_and_gate_uses_it_as_envelope() {
        let arp = |mode, range| SynthArpDecoded {
            mode,
            range,
            ..Default::default()
        };
        let low = applied(&layer(arp(0, 0), true));
        assert_eq!((low.arp_octave_range, low.perf.range_extra_thirds), (1, 0));
        let high = applied(&layer(arp(0, 127), true));
        assert_eq!(
            (high.arp_octave_range, high.perf.range_extra_thirds),
            (4, 0)
        );
        let mid = applied(&layer(arp(1, 64), true));
        // the ARM's RANGE law: raw 64 is three octaves
        assert_eq!((mid.arp_octave_range, mid.perf.range_extra_thirds), (3, 0));
        let gate = applied(&layer(arp(2, 127), true));
        assert_eq!(gate.perf.gate_env, 1.0);
        assert_eq!(
            gate.arp_octave_range, 1,
            "Gate leaves the octave range alone"
        );
    }

    #[test]
    fn the_first_nine_divisions_are_the_firmware_grids() {
        let csv = include_str!("../../../docs/research/data/arp-grid-steps.csv");
        let mut n = 0;
        for line in csv.lines().skip(1) {
            let f: Vec<&str> = line.split(',').collect();
            let (entry, points): (usize, f32) = (f[1].parse().unwrap(), f[3].parse().unwrap());
            // 32 units per grid, two points per step, entry 6 = 1/16
            let beats = ClockDivision::from_index(entry as i32).beats();
            assert!((beats - 8.0 / points).abs() < 1e-5, "entry {entry}");
            assert!(entry < CLOCK_DIVISIONS);
            n += 1;
        }
        assert_eq!(n, 2 * CLOCK_DIVISIONS);
    }

    #[test]
    fn under_the_step_law_alone_a_panel_range_reloads_with_the_same_notes() {
        let law = || {
            let mut s = SynthLayer::new(48_000.0);
            s.set_arp_step_law(true);
            s.arp_mode = ArpMode::Up;
            s
        };
        for thirds in 0..=9u8 {
            let mut s = law();
            s.arp_octave_range = 1 + thirds / 3;
            s.perf.range_extra_thirds = thirds % 3;
            let mut dec = layer(SynthArpDecoded::default(), true);
            invert_arp_modes(&s, &mut dec);
            let mut back = law();
            apply_arp_modes(&mut back, &dec);
            assert_eq!(back.panel_range_raw(), s.panel_range_raw(), "{thirds}");
        }
    }

    #[test]
    fn store_keeps_the_raw_range_that_plays_and_an_unedited_one_bit_for_bit() {
        let cutoff = crate::morph::MorphParameter::new(0.0);
        // Both pairs show one panel step and play a different number of notes. That holds without
        // the RANGE law (default on since D1314a), under which each pool has its own panel step.
        for (step_law, stored, played) in [(false, 16, 8), (true, 24, 16)] {
            let store = |range_law: bool, raw: u8, edit: Option<u8>| {
                let base = layer(
                    SynthArpDecoded {
                        range: raw,
                        ..Default::default()
                    },
                    true,
                );
                let mut s = SynthLayer::new(48_000.0);
                s.set_arp_range_law(range_law);
                s.set_arp_step_law(step_law);
                crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff.clone(), &base);
                if let Some(raw) = edit {
                    s.arp_range_raw = raw; // as GROUP copies it from another layer
                }
                let mut dec = base.clone();
                crate::synth_params_export::export_decoded_layer(&s, &cutoff, &mut dec);
                let mut inverted = base;
                invert_arp_modes(&s, &mut inverted);
                (dec.arp.range, inverted.arp.range)
            };
            assert_eq!(store(false, stored, Some(played)), (played, played));
            for raw in 0..=127 {
                for range_law in [false, true] {
                    let at = format!("range law {range_law}, step law {step_law}");
                    assert_eq!(store(range_law, raw, None), (raw, raw), "{at}");
                }
            }
        }
    }

    #[test]
    fn a_direction_edited_in_poly_is_stored() {
        let poly = SynthArpDecoded {
            mode: 1,
            ..Default::default()
        };
        let base = layer(poly, true);
        let mut s = SynthLayer::new(48_000.0);
        let cutoff = crate::morph::MorphParameter::new(0.0);
        crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff.clone(), &base);
        s.arp_direction = 1;
        let mut dec = base.clone();
        crate::synth_params_export::export_decoded_layer(&s, &cutoff, &mut dec);
        assert_eq!(dec.arp.direction, 1);
    }

    #[test]
    fn under_the_range_law_a_panel_range_survives_save_and_reload() {
        let law = || {
            let mut s = SynthLayer::new(48_000.0);
            s.arp_range_law = true;
            s.arp_mode = ArpMode::Up;
            s
        };
        for thirds in 0..=9u8 {
            let mut s = law();
            s.arp_octave_range = 1 + thirds / 3;
            s.perf.range_extra_thirds = thirds % 3;
            let mut dec = layer(SynthArpDecoded::default(), true);
            invert_arp_modes(&s, &mut dec);
            let mut back = law();
            apply_arp_modes(&mut back, &dec);
            let got = (back.arp_octave_range, back.perf.range_extra_thirds);
            assert_eq!(got, (s.arp_octave_range, s.perf.range_extra_thirds));
            assert_eq!(back.panel_range_raw(), s.panel_range_raw(), "{thirds}");
        }
    }

    #[test]
    fn the_range_law_can_be_switched_on_after_the_program_loads() {
        let dec = layer(
            SynthArpDecoded {
                range: 64,
                ..Default::default()
            },
            true,
        );
        let mut s = applied(&dec);
        s.set_arp_step_law(false); // the range law switch alone
        s.set_arp_range_law(true);
        assert_eq!((s.arp_octave_range, s.perf.range_extra_thirds), (3, 0));
        assert_eq!(s.panel_range_raw(), 64.0);
        s.set_arp_range_law(false);
        assert_eq!((s.arp_octave_range, s.perf.range_extra_thirds), (2, 2));
    }

    #[test]
    fn under_the_range_law_store_keeps_an_edit_the_old_decode_would_hide() {
        // Raw 64 is 6 thirds under the law and 5 on the old scale: an edit to 5 must be stored.
        let mut dec = layer(
            SynthArpDecoded {
                range: 64,
                ..Default::default()
            },
            true,
        );
        let mut s = SynthLayer::new(48_000.0);
        s.set_arp_step_law(false); // the walk without the step law
        s.arp_range_law = true;
        let cutoff = crate::morph::MorphParameter::new(0.0);
        crate::synth_params::apply_decoded_layer(&mut s, &mut cutoff.clone(), &dec);
        s.arp_octave_range = 2;
        s.perf.range_extra_thirds = 2;
        crate::synth_params_export::export_decoded_layer(&s, &cutoff, &mut dec);
        assert_eq!(dec.arp.range, 56);
    }
}
