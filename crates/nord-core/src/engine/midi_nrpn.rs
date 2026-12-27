//! Received NRPNs that have an engine setting (`docs/research/midi-cc-firmware.md`).
//!
//! VERIFIED (ARM run, `tools/arm_midi_cc.py`): the parameter each number writes, and the value
//! law of [`scaled`]. The value acts on the focused layer of its section; the engine has no MIDI
//! focus, so it takes layer A (the firmware's boot focus), as the drawbar CCs do.

use super::*;
use crate::cbin::piano_preset::timbre_of_raw;
use crate::cbin::synth_raw::filter_model_of_type;
use crate::organ::OrganModel;
use crate::piano::VelocityTouch;
use crate::synth::{LfoDestination, LfoShape, NotePriority, VibratoMode};

/// The parameter value of a 7-bit NRPN `value` for a range `0..=max` (`max < 128`):
/// `floor(value * (max + 1) / 128)`.
fn scaled(value: u8, max: u8) -> u8 {
    (u16::from(value) * (u16::from(max) + 1) / 128) as u8
}

impl Stage4Engine {
    /// Applies NRPN `param` (`msb << 7 | lsb`) with 14-bit `data`. Numbers without an engine
    /// setting and data above 127 do nothing. No allocation.
    pub(super) fn apply_nrpn(&mut self, param: u16, data: u16) {
        let Ok(v @ 0..=127) = u8::try_from(data) else {
            return;
        };
        let (msb, lsb) = (param >> 7, param & 127);
        let on = scaled(v, 1) == 1;
        let organ = &mut self.organ_a;
        let piano = &mut self.piano_a;
        let synth = &mut self.synth_a;
        match (msb, lsb) {
            // `Edt_Org_kModel`: B3, Vox, Farfisa, Pipe 1, Pipe 2, B3 Bass.
            (2, 16) => {
                let model = scaled(v, 5);
                organ.model = match model {
                    1 => OrganModel::Vox,
                    2 => OrganModel::Farfisa,
                    3 => OrganModel::Pipe1,
                    4 => OrganModel::Pipe2,
                    _ => OrganModel::B3,
                };
                organ.b3_bass_mode = model == 5;
            }
            (2, 18) => organ.percussion_enabled = on,
            (2, 21) => organ.percussion_third_harmonic = on,
            (2, 22) => organ.percussion_fast_decay = on,
            (2, 23) => organ.percussion_soft = on,
            (2, 40) => piano.unison = scaled(v, 3),
            (2, 41) => {
                let raw = scaled(v, 7);
                piano.timbre = timbre_of_raw(raw);
                piano.timbre_rocker = Some(raw);
            }
            (2, 42) => piano.dyn_comp = scaled(v, 3),
            (2, 43) => {
                piano.touch = match scaled(v, 2) {
                    0 => VelocityTouch::Heavy,
                    2 => VelocityTouch::Light,
                    _ => VelocityTouch::Medium,
                }
            }
            // `Edt_Pno_kAcoustic`: bit 0 string resonance, bit 1 soft release.
            (2, 44) => {
                let bits = scaled(v, 3);
                piano.string_resonance_enabled = bits & 1 != 0;
                piano.soft_release = bits & 2 != 0;
            }
            // VERIFIED (run, `tools/arm_midi_cc.py`): 0 Poly, 1 Mono, 2 Legato (the legato DSP word).
            (3, 16) => {
                let mode = scaled(v, 2);
                synth.mono = mode != 0;
                synth.legato = mode == 2;
            }
            (3, 17) => {
                synth.note_priority = match scaled(v, 2) {
                    1 => NotePriority::Lo,
                    2 => NotePriority::Hi,
                    _ => NotePriority::Off,
                }
            }
            (3, 18) => synth.unison = scaled(v, 3),
            (3, 19) => {
                synth.vibrato_mode = match scaled(v, 5) {
                    1 => VibratoMode::On,
                    2 => VibratoMode::Delay,
                    3 => VibratoMode::Wheel,
                    4 => VibratoMode::Aftertouch,
                    5 => VibratoMode::Pedal,
                    _ => VibratoMode::Off,
                }
            }
            (3, 32) => synth.osc_env_velocity = on,
            (3, 33) => synth.osc_env_to_pitch = on,
            (3, 48) => synth.filter_on = on,
            (3, 49) => synth.filter_drive = f32::from(scaled(v, 3)) / 3.0,
            (3, 50) => synth.kb_track = scaled(v, 3),
            (3, 51) => {
                let raw = scaled(v, 5);
                synth.filter_model = filter_model_of_type(u32::from(raw));
                synth.filter_raw3 = raw == 3;
            }
            (3, 56) => synth.amp_velocity = f32::from(scaled(v, 3)) / 3.0,
            (3, 64) => synth.filter_env_vel_amount = f32::from(u8::from(on)),
            (3, 73) => synth.perf.pattern_on = on,
            (3, 75) => synth.perf.zigzag = on,
            (3, 80) => {
                synth.lfo_shape = match scaled(v, 4) {
                    1 => LfoShape::SawDown,
                    2 => LfoShape::Saw,
                    3 => LfoShape::Square,
                    4 => LfoShape::SampleAndHold,
                    _ => LfoShape::Triangle,
                }
            }
            (3, 81) => {
                synth.lfo_dest = match scaled(v, 3) {
                    1 => LfoDestination::OscCtrl,
                    2 => LfoDestination::OscPitch,
                    3 => LfoDestination::FilterCutoff,
                    _ => LfoDestination::Off,
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::FilterModel;

    fn cc(e: &mut Stage4Engine, controller: u8, value: u8) {
        e.handle_midi(MidiEvent::ControlChange {
            channel: 0,
            controller,
            value,
        });
    }

    fn nrpn(e: &mut Stage4Engine, msb: u8, lsb: u8, value: u8) {
        for (c, v) in [(99, msb), (98, lsb), (6, 0), (38, value)] {
            cc(e, c, v);
        }
    }

    #[test]
    fn scaled_follows_the_thresholds_seen_on_the_firmware() {
        assert_eq!([21, 22, 63, 64, 127].map(|v| scaled(v, 5)), [0, 1, 2, 3, 5]);
        assert_eq!([31, 32, 64, 96].map(|v| scaled(v, 3)), [0, 1, 2, 3]);
    }

    #[test]
    fn organ_piano_and_synth_numbers_reach_layer_a() {
        let mut e = Stage4Engine::new(48_000.0);
        nrpn(&mut e, 2, 16, 127);
        assert!(e.organ_a.b3_bass_mode && e.organ_a.model == OrganModel::B3);
        nrpn(&mut e, 2, 16, 64);
        assert!(!e.organ_a.b3_bass_mode && e.organ_a.model == OrganModel::Pipe1);
        assert_eq!(e.organ_b.model, OrganModel::B3, "layer B is not focused");
        for lsb in [18, 21, 22, 23] {
            nrpn(&mut e, 2, lsb, 127);
        }
        let o = &e.organ_a;
        assert!(o.percussion_enabled && o.percussion_third_harmonic);
        assert!(o.percussion_fast_decay && o.percussion_soft);
        for (lsb, v) in [(40, 127), (42, 64), (43, 127), (44, 127), (41, 16)] {
            nrpn(&mut e, 2, lsb, v);
        }
        let p = &e.piano_a;
        assert_eq!(
            (p.unison, p.dyn_comp, p.touch),
            (3, 2, VelocityTouch::Light)
        );
        assert!(p.string_resonance_enabled && p.soft_release);
        assert_eq!((p.timbre, p.timbre_rocker), (timbre_of_raw(1), Some(1)));
        nrpn(&mut e, 3, 16, 127);
        assert!(e.synth_a.mono && e.synth_a.legato);
        nrpn(&mut e, 3, 16, 64);
        assert!(e.synth_a.mono && !e.synth_a.legato);
        for (lsb, v) in [
            (17, 127),
            (18, 64),
            (19, 127),
            (51, 127),
            (80, 127),
            (81, 64),
        ] {
            nrpn(&mut e, 3, lsb, v);
        }
        let s = &e.synth_a;
        assert_eq!((s.note_priority, s.unison), (NotePriority::Hi, 2));
        assert_eq!(s.vibrato_mode, VibratoMode::Pedal);
        assert_eq!(s.filter_model, FilterModel::HighPass);
        assert_eq!(s.lfo_shape, LfoShape::SampleAndHold);
        assert_eq!(s.lfo_dest, LfoDestination::OscPitch);
        for (lsb, v) in [
            (32, 127),
            (33, 127),
            (48, 127),
            (49, 127),
            (50, 127),
            (56, 127),
        ] {
            nrpn(&mut e, 3, lsb, v);
        }
        for lsb in [64, 73, 75] {
            nrpn(&mut e, 3, lsb, 127);
        }
        let s = &e.synth_a;
        assert!(s.osc_env_velocity && s.osc_env_to_pitch && s.filter_on);
        assert_eq!((s.filter_drive, s.kb_track, s.amp_velocity), (1.0, 3, 1.0));
        assert_eq!(s.filter_env_vel_amount, 1.0);
        assert!(s.perf.pattern_on && s.perf.zigzag);
        assert_eq!(e.synth_b.unison, 0);
    }

    #[test]
    fn nothing_acts_without_both_data_bytes_or_above_127() {
        let mut e = Stage4Engine::new(48_000.0);
        for (c, v) in [(99, 2), (98, 16), (38, 127)] {
            cc(&mut e, c, v);
        }
        assert_eq!(e.organ_a.model, OrganModel::B3, "no data MSB yet");
        cc(&mut e, 6, 1);
        assert_eq!(e.organ_a.model, OrganModel::B3, "255 is out of range");
    }
}
