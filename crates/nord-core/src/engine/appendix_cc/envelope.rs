//! Amp, filter and oscillator envelope controllers. A value writes the time the program decoder
//! reads for that stored knob, and the knob itself where the strip chain plays it.

use super::*;
use crate::cbin::{ENV_ATTACK_MS_TABLE, ENV_DECAY_MS_TABLE, ENV_RELEASE_MS_TABLE};
use crate::synth_params::{is_hold, ms_to_sec};

impl Stage4Engine {
    pub(super) fn envelope_cc(&mut self, controller: u8, v: u8) {
        let synth = &mut self.synth_a;
        match controller {
            OSC_ATTACK => {
                synth.osc_env_attack_sec = ms_to_sec(ENV_ATTACK_MS_TABLE[usize::from(v)]);
            }
            OSC_DECAY => {
                synth.osc_env_decay_sec = ms_to_sec(ENV_DECAY_MS_TABLE[usize::from(v)]);
            }
            OSC_RELEASE => {
                synth.osc_env_release_sec = ms_to_sec(ENV_RELEASE_MS_TABLE[usize::from(v)]);
            }
            AMP_ATTACK => {
                synth.attack_sec = ms_to_sec(ENV_ATTACK_MS_TABLE[usize::from(v)]);
                if let Some(k) = &mut synth.strip_knobs {
                    k.amp.attack = v;
                }
            }
            AMP_DECAY => {
                let ms = ENV_DECAY_MS_TABLE[usize::from(v)];
                synth.decay_sec = ms_to_sec(ms);
                synth.sustain_level = if is_hold(ms) { 1.0 } else { 0.0 };
                if let Some(k) = &mut synth.strip_knobs {
                    k.amp.decay = v;
                }
            }
            AMP_RELEASE => {
                synth.release_sec = ms_to_sec(ENV_RELEASE_MS_TABLE[usize::from(v)]);
                if let Some(k) = &mut synth.strip_knobs {
                    k.amp.release = v;
                }
            }
            _ => self.filter_env_cc(controller, v),
        }
    }

    /// Filter envelope ADR. A layer whose filter envelope still follows the amp envelope starts
    /// its own from those values, so only the addressed stage changes.
    fn filter_env_cc(&mut self, controller: u8, v: u8) {
        let synth = &mut self.synth_a;
        if !synth.filter_env_dedicated {
            synth.filter_env_dedicated = true;
            synth.filter_env_attack_sec = synth.attack_sec;
            synth.filter_env_decay_sec = synth.decay_sec;
            synth.filter_env_release_sec = synth.release_sec;
            if let Some(k) = &mut synth.strip_knobs {
                k.filter = k.amp;
            }
        }
        let i = usize::from(v);
        match controller {
            FILTER_ATTACK => synth.filter_env_attack_sec = ms_to_sec(ENV_ATTACK_MS_TABLE[i]),
            FILTER_DECAY => synth.filter_env_decay_sec = ms_to_sec(ENV_DECAY_MS_TABLE[i]),
            _ => synth.filter_env_release_sec = ms_to_sec(ENV_RELEASE_MS_TABLE[i]),
        }
        if let Some(k) = &mut synth.strip_knobs {
            match controller {
                FILTER_ATTACK => k.filter.attack = v,
                FILTER_DECAY => k.filter.decay = v,
                _ => k.filter.release = v,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{cc, engine};
    use super::*;
    use crate::synth::StripKnobs;

    #[test]
    fn envelopes_move_the_times_and_the_stored_knobs() {
        let mut e = engine();
        e.synth_a.strip_knobs = Some(StripKnobs::default());
        e.synth_a.filter_env_dedicated = false;
        cc(&mut e, AMP_ATTACK, 100);
        cc(&mut e, AMP_DECAY, 127);
        cc(&mut e, AMP_RELEASE, 40);
        let s = &e.synth_a;
        assert_eq!(s.attack_sec, ms_to_sec(ENV_ATTACK_MS_TABLE[100]));
        assert_eq!(
            (s.sustain_level, s.strip_knobs.unwrap().amp.decay),
            (1.0, 127)
        );
        assert_eq!(s.release_sec, ms_to_sec(ENV_RELEASE_MS_TABLE[40]));
        cc(&mut e, FILTER_DECAY, 20);
        let s = &e.synth_a;
        let k = s.strip_knobs.unwrap();
        assert!(s.filter_env_dedicated);
        assert_eq!(s.filter_env_attack_sec, s.attack_sec, "kept from the amp");
        assert_eq!(s.filter_env_decay_sec, ms_to_sec(ENV_DECAY_MS_TABLE[20]));
        assert_eq!(
            (k.filter.attack, k.filter.decay, k.filter.release),
            (100, 20, 40)
        );
        cc(&mut e, FILTER_ATTACK, 1);
        cc(&mut e, FILTER_RELEASE, 2);
        let k = e.synth_a.strip_knobs.unwrap();
        assert_eq!((k.filter.attack, k.filter.release), (1, 2));
        for c in [OSC_ATTACK, OSC_DECAY, OSC_RELEASE] {
            cc(&mut e, c, 127);
        }
        let s = &e.synth_a;
        assert_eq!(s.osc_env_attack_sec, ms_to_sec(ENV_ATTACK_MS_TABLE[127]));
        assert_eq!(s.osc_env_decay_sec, ms_to_sec(ENV_DECAY_MS_TABLE[127]));
        assert_eq!(s.osc_env_release_sec, ms_to_sec(ENV_RELEASE_MS_TABLE[127]));
    }
}
