//! Effect controllers of Appendix II (p.69): Delay dry/wet, tempo and feedback, the Amp/EQ mid
//! frequency and the Rotary drive. Opt-in with the rest of `appendix_cc` (D1877).
//!
//! VERIFIED (value handed to the firmware's parameter store, all 128 values):
//! `tools/arm_midi_cc_open.py laws`, `docs/research/data/midi-cc-laws.csv`, checked by the test
//! `the_measured_laws_are_the_ones_used`: `v` itself for CC 93, 95, 107 and 110, `v * 128` (the
//! same law over `0..16383`) for CC 94. The conversion to engine units is the one a program load uses for the same field.
//! ASSUMED: the value reaches every FX chain, as CC 85 and CC 106 do; the firmware writes the
//! FX-focused layer and the engine has no FX focus.
//!
//! Not received: CC 89 (Mod 2 amount), CC 113 (Reverb amount) and CC 102..=104 (EQ gains), since
//! the engine stores an off unit as a zero amount and these would switch it on; CC 86 / 90 (Mod
//! rates).

use super::*;
use crate::cbin::FxDecoded;
use crate::fx::eq_freq_hz_from_norm;

pub(super) const DELAY_MIX: u8 = 93;
pub(super) const DELAY_RATE: u8 = 94;
pub(super) const DELAY_FEEDBACK: u8 = 95;
pub(super) const EQ_MID_FREQ: u8 = 107;
pub(super) const ROTARY_DRIVE: u8 = 110;

impl Stage4Engine {
    pub(super) fn effect_cc(&mut self, controller: u8, v: u8) {
        let norm = f32::from(v) / 127.0;
        match controller {
            DELAY_MIX => {
                for fx in self.fx_chains.iter_mut() {
                    fx.morph.delay_mix.base = norm;
                    // a switched off delay holds mix 0, as after a program load
                    fx.delay_mix = if fx.delay_enabled { norm } else { 0.0 };
                }
            }
            DELAY_RATE => {
                let raw = u16::from(v) * 128;
                let mut dec = FxDecoded::default();
                dec.delay_rate_norm = f32::from(raw) / 16_383.0;
                for fx in self.fx_chains.iter_mut() {
                    fx.morph.delay_rate.base = dec.delay_rate_norm;
                    fx.delay_rate_raw = Some(raw);
                    fx.delay_time_pending = false;
                    fx.delay_time_ms = dec.delay_time_ms();
                    if fx.delay_sync_beats.is_some() {
                        fx.delay_sync_beats = Some(dec.delay_sync_beats());
                    }
                }
            }
            DELAY_FEEDBACK => {
                for fx in self.fx_chains.iter_mut() {
                    fx.morph.delay_feedback.base = norm;
                    fx.delay_feedback_knob = norm;
                    fx.delay_feedback = norm.min(0.95);
                }
            }
            EQ_MID_FREQ => {
                for fx in self.fx_chains.iter_mut() {
                    fx.morph.eq_mid_freq.base = norm;
                    fx.eq_mid_freq_hz = eq_freq_hz_from_norm(norm);
                    fx.eq_mid_freq_index = Some(v);
                }
            }
            ROTARY_DRIVE => {
                self.organ_a.rotary_drive = norm;
                self.organ_b.rotary_drive = norm;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cc, engine};
    use super::*;

    #[test]
    fn delay_controllers_move_every_chain_and_leave_an_off_delay_silent() {
        let mut e = engine();
        e.fx_chains[0].delay_enabled = true;
        e.fx_chains[0].delay_sync_beats = Some(0.5);
        for c in [DELAY_MIX, DELAY_FEEDBACK, DELAY_RATE] {
            cc(&mut e, c, 127);
        }
        let (on, off) = (&e.fx_chains[0], &e.fx_chains[1]);
        assert_eq!((on.delay_mix, off.delay_mix), (1.0, 0.0));
        assert_eq!(off.morph.delay_mix.base, 1.0);
        assert_eq!((on.delay_feedback, on.delay_feedback_knob), (0.95, 1.0));
        assert_eq!(on.delay_rate_raw, Some(127 * 128));
        assert_eq!(on.delay_time_ms, crate::fx::delay_time_ms_from_index(127));
        let beats = crate::fx::delay_sync_beats_from_index(127);
        assert_eq!(on.delay_sync_beats, Some(beats));
        assert_eq!(off.delay_sync_beats, None, "a free delay stays free");
    }

    #[test]
    fn mid_frequency_and_rotary_drive_follow_the_program_conversions() {
        let mut e = engine();
        cc(&mut e, EQ_MID_FREQ, 32);
        cc(&mut e, ROTARY_DRIVE, 127);
        let fx = &e.fx_chains[3];
        assert_eq!(fx.eq_mid_freq_index, Some(32));
        assert_eq!(fx.eq_mid_freq_hz, eq_freq_hz_from_norm(32.0 / 127.0));
        assert_eq!((e.organ_a.rotary_drive, e.organ_b.rotary_drive), (1.0, 1.0));
    }

    #[test]
    fn they_need_the_appendix_switch() {
        let mut e = Stage4Engine::new(48_000.0);
        let before = e.organ_a.rotary_drive;
        cc(&mut e, ROTARY_DRIVE, 127);
        assert_eq!(e.organ_a.rotary_drive, before);
    }

    /// Every controller of this module has its measured law in the table of the ARM run.
    #[test]
    fn the_measured_laws_are_the_ones_used() {
        let table = include_str!("../../../../../docs/research/data/midi-cc-laws.csv");
        for (number, range) in [
            (DELAY_MIX, "0,127"),
            (DELAY_RATE, "0,16383"),
            (DELAY_FEEDBACK, "0,127"),
            (EQ_MID_FREQ, "0,127"),
            (ROTARY_DRIVE, "0,127"),
        ] {
            let prefix = format!("{number},");
            let row = table.lines().find(|l| l.starts_with(&prefix)).unwrap();
            assert!(row.ends_with(&format!(",{range},0")), "{row}");
        }
        assert_eq!(knob(127, 0, 16_383), 127 * 128);
    }
}
