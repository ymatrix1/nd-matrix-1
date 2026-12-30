//! What a held key's release does to the voices of a struck key: each moves to the gain of the
//! keys still held, linearly over 100 ms (`docs/research/piano-resonance-voices.md` s8).

use super::super::PianoLayer;
use super::{by_key_weight, engine_gain, extra_voice, level, Resonance};

/// VERIFIED: the time of the linear move of a struck key's voice to its new gain after a held
/// key is let go (the ARM's ramp argument, 100 ms for every partial).
/// Checked by `tools/arm_piano_resonance_voices.py`.
const RETARGET_S: f32 = 0.1;

impl Resonance {
    /// Sets a linear move from `gain` to `target` over the retarget time.
    #[inline]
    fn move_to(&mut self, gain: f32, target: f32, sample_rate: f32) {
        self.target = target;
        self.step = (target - gain) / (RETARGET_S * sample_rate).max(1.0);
    }

    /// For a releasing voice of a struck key: fades it out, however the release was asked for.
    /// `true` once it is silent.
    #[inline]
    pub(in crate::piano) fn fade_out(&mut self, gain: f32, sample_rate: f32) -> bool {
        if self.target > 0.0 {
            self.move_to(gain, 0.0, sample_rate);
        }
        gain <= 0.0
    }
}

impl PianoLayer {
    /// Moves every voice of a struck key to the gain of the held keys it still has: those down
    /// or held by the sostenuto. Under the damper pedal nothing moves until the lift.
    ///
    /// VERIFIED: the damper and sostenuto behaviour, by the pedal scenarios of
    /// `tools/arm_piano_resonance_voices.py`. ASSUMED: the Octave setting and sound data of the
    /// moment of release are used.
    pub(in crate::piano) fn retarget_struck_resonance(&mut self) {
        if !self.damper_pedal_down {
            self.retarget_struck_resonance_without(0, 0);
        }
    }

    /// [`Self::retarget_struck_resonance`] for the voices started after serial `since`, counting
    /// the keys in `gone` as let go even when down again (releases replayed at a pedal lift).
    pub(in crate::piano) fn retarget_struck_resonance_without(&mut self, gone: u128, since: u64) {
        let mut held = 0u128;
        for (n, &down) in self.undamped_keys.iter().enumerate() {
            held |= u128::from(down) << n;
        }
        held &= !gone;
        for v in &self.voices {
            if v.active && v.sostenuto_held && v.resonance.is_none() {
                held |= 1 << v.note.min(127);
            }
        }
        let tables = self.resonance_tables.clone();
        let octave = i32::from(self.octave_steps()) * 12;
        // As the firmware, the level word is read again at the release.
        let word = self
            .sound
            .as_ref()
            .and_then(|s| s.firmware_level.as_deref())
            .map(|model| self.partial_level_word(model));
        for v in &mut self.voices {
            let Some(r) = v.resonance.as_mut().filter(|r| r.is_struck()) else {
                continue;
            };
            if !v.active || v.releasing || v.serial <= since || r.keys & !held == 0 {
                continue;
            }
            r.keys &= held;
            let struck = (i32::from(r.struck) + octave).clamp(0, 127);
            let (mut sum, mut count) = (0u32, 0u32);
            let mut rest = r.keys;
            while rest != 0 {
                let n = rest.trailing_zeros() as i32;
                rest &= rest - 1;
                let key = (n + octave).clamp(0, 127);
                let interval = key - struck;
                if let Some((_, weight)) = tables.as_ref().and_then(|t| t.interval(interval)) {
                    sum = sum.saturating_add(by_key_weight(weight, key as u8));
                    count += 1;
                }
            }
            match word.filter(|_| count > 0) {
                Some(word) => {
                    let gain =
                        level::struck_gain_q23(sum, count, word) as f32 / extra_voice::Q23_ONE;
                    let zone = self.strike_gain[usize::from(r.struck.min(127))];
                    r.move_to(v.gain, engine_gain(gain * zone), self.sample_rate);
                }
                None => {
                    // When a lifted job builds a voice whose held keys were already released under
                    // the pedal (`since > 0`), the firmware ramps down from the built gain over
                    // 100 ms rather than starting at 0.0 (`docs/research/piano-resonance-voices.md` s12).
                    let start = if since > 0 && v.gain == 0.0 {
                        r.target
                    } else {
                        v.gain
                    };
                    v.gain = start;
                    v.releasing = true;
                    r.move_to(start, 0.0, self.sample_rate);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{gains, layer, tables};
    use super::*;
    use std::sync::Arc;

    /// The live struck key voice, as `(releasing, gain)`.
    fn struck(p: &PianoLayer) -> Option<(bool, f32)> {
        p.voices
            .iter()
            .find(|v| v.active && v.resonance.is_some_and(|r| r.is_struck()))
            .map(|v| (v.releasing, v.gain))
    }

    fn run(p: &mut PianoLayer, samples: usize) {
        for _ in 0..samples {
            p.render_frame();
        }
    }

    #[test]
    fn a_released_held_key_moves_the_struck_voice_linearly_over_100_ms() {
        // Keys 48 and 72 both reinforce the struck key 60 (partials 0 and 1).
        let mut tables = Arc::try_unwrap(tables()).unwrap();
        tables.intervals[1] = (12, 0, 2 << 21);
        let mut p = layer(0);
        p.resonance_tables = Some(Arc::new(tables));
        p.note_on(48, 90);
        p.note_on(72, 90);
        p.note_on(60, 100);
        run(&mut p, 96);
        let both = struck(&p).unwrap().1;
        p.note_off(72);
        // Alone, key 48 gives the gain of a strike that found only key 48 held.
        let mut one = layer(0);
        one.note_on(48, 90);
        one.note_on(60, 100);
        let alone = gains(&mut one).1;
        assert!((both - alone).abs() > 1e-3);
        run(&mut p, 2400);
        let (releasing, half) = struck(&p).unwrap();
        assert!(!releasing && (half - (both + alone) / 2.0).abs() < 1e-4);
        run(&mut p, 2401);
        assert!((struck(&p).unwrap().1 - alone).abs() < 1e-6);
        p.note_off(48);
        run(&mut p, 2400);
        let (releasing, half) = struck(&p).unwrap();
        assert!(releasing && (half - alone / 2.0).abs() < 1e-4);
        run(&mut p, 2402);
        assert_eq!(struck(&p), None);
    }

    #[test]
    fn a_pedal_or_sostenuto_lift_moves_the_struck_voice() {
        for sostenuto in [false, true] {
            let mut p = layer(0);
            p.note_on(48, 90);
            p.note_on(60, 100);
            run(&mut p, 96);
            let held = struck(&p).unwrap().1;
            if sostenuto {
                p.set_sostenuto_pedal(true, 127);
            } else {
                p.set_damper_pedal(true, 127);
            }
            p.note_off(48);
            p.note_off(60);
            run(&mut p, 4800);
            assert_eq!(struck(&p), Some((false, held)), "sostenuto {sostenuto}");
            if sostenuto {
                p.set_sostenuto_pedal(false, 0);
            } else {
                p.set_damper_pedal(false, 0);
            }
            run(&mut p, 2400);
            let (releasing, half) = struck(&p).unwrap();
            assert!(releasing && (half - held / 2.0).abs() < 1e-4);
            run(&mut p, 2402);
            assert_eq!(struck(&p), None);
        }
    }
}
