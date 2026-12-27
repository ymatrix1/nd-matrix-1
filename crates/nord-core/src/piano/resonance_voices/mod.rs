//! The String Res resonance voices of the firmware (`--firmware-piano-resonance-voices`, opt-in).
//! Research: `docs/research/piano-resonance-voices.md`.
//!
//! With String Res on, the sustain pedal up and other keys held, a strike of key `S` starts
//! extra sample voices (ARM job `0xC00AE174`):
//!
//! * one for each held key `H < max(S, 64)`: its softest normal stroke, gain `0.25 (v / 127)^2`
//!   with `v` the internal velocity of the strike divided by 8;
//! * one for each partial of `S` that a held key reinforces (the interval `H - S` is in the
//!   firmware's table): the stroke of key `S + partial` at position `T - T/3 + 75`, gain
//!   `3/16 * level / sqrt(n) * sum(weight * 10^((H - 60) / 80))`, `level` as in `level.rs`.
//!
//! VERIFIED (ARM runs, `tools/arm_piano_resonance_voices.py`): keys, positions and gain words.
//! EMPIRICAL: the rise times (the tables' milliseconds). They matched the ARM's rise argument in
//! one uncommitted run on Velvet Grand (35 voices); the tool does not compare them. ASSUMED: a voice ends with its held key(s) by the normal release (the struck
//! key's voice with a 22 ms time constant, measured on one case); a new strike replaces the
//! voice of the same key; only free voice slots are used; the firmware's rebuild at pedal up and
//! its reuse of quiet voices by the DSP levels are not ported.

mod level;
pub(crate) mod tables;

pub use tables::resonance_voices_status;

use super::npno_level::NpnoLevel;
use super::{extra_voice, soft_pedal, soft_stroke, timbre_gain, NpnoSound, PianoLayer, PianoVoice};
use std::sync::Arc;
use tables::{ResonanceTables, PARTIALS};

/// VERIFIED: the stroke position of a held key's voice (ARM word `0xD2`).
/// Checked by `tools/arm_piano_resonance_voices.py`.
const HELD_POSITION: u16 = 210;
/// VERIFIED: the gain of a held key's voice at full velocity (Q23 `0x200000`).
/// Checked by `tools/arm_piano_resonance_voices.py`.
const HELD_GAIN: f32 = 0.25;
/// EMPIRICAL: release time constant of the struck key's voices (one ARM run).
const STRUCK_RELEASE_TAU_S: f32 = 0.0221;
/// VERIFIED: a held key gets its own voice below the struck key or below this key (ARM runs
/// with keys 60 to 72 around the boundary).
/// Checked by `tools/arm_piano_resonance_voices.py`.
const HELD_VOICE_KEY: u8 = 64;
/// Last key of the keyboard range a partial may reach (MIDI 108).
/// ASSUMED: the top of an 88 key piano. No scenario of `tools/arm_piano_resonance_voices.py`
/// reaches it (the first undamped key stops the partials far below), so no check shows that the
/// ARM stops here; a run on a sound whose file byte `0x439` is above 108 would.
const LAST_KEY: i32 = 108;

/// What makes a voice a String Res voice.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Resonance {
    /// Partial of the struck key, `None` for a held key's own voice.
    partial: Option<u8>,
    /// Played notes of the held keys the voice belongs to.
    keys: u128,
    /// Gain the voice rises to, and the rise per sample.
    target: f32,
    step: f32,
}

impl Resonance {
    /// The voice's gain one sample later.
    #[inline]
    pub(crate) fn rise(&self, gain: f32) -> f32 {
        (gain + self.step).min(self.target)
    }

    /// Release factor per sample of a struck key's voice, `None` for the normal release.
    #[inline]
    pub(crate) fn release_factor(&self, inv_fs: f32) -> Option<f32> {
        self.partial.map(|_| (-inv_fs / STRUCK_RELEASE_TAU_S).exp())
    }

    /// `true` for a voice of the struck key, which no note-off of a single key ends.
    pub(crate) fn is_struck(&self) -> bool {
        self.partial.is_some()
    }
}

/// `T - T/3 + 75`: the stroke position of the struck key's voices (ARM `0xC00AEAD0..0xC00AEAF4`).
fn struck_position(t: u16) -> u16 {
    t - t / 3 + 75
}

/// Held keys up to the first undamped one, as `(played note, sounding key)`.
type Held = ([(u8, u8); 128], usize);

/// One voice to start.
struct Start {
    note: u8,
    key: u8,
    record: u16,
    q23: u32,
    cents: f32,
    resonance: Resonance,
}

impl PianoLayer {
    /// Reads the tables once, if an OS update file is named. Setup-time call (reads the file).
    pub fn preload_resonance_voices(&mut self) {
        if !self.resonance_tables_tried {
            self.resonance_tables = tables::from_env().ok().flatten();
            self.resonance_tables_tried = true;
        }
    }

    /// Switches the firmware String Res voices. Without an OS update file nothing changes (D22).
    pub fn set_firmware_resonance_voices(&mut self, on: bool) {
        if on {
            self.preload_resonance_voices();
        }
        self.firmware_resonance_voices = on;
    }

    /// Whether the firmware voices replace the engine's modal resonators.
    pub(super) fn resonance_voices_active(&self) -> bool {
        self.firmware_resonance_voices && self.resonance_tables.is_some()
    }

    fn sounding(&self, note: u8) -> u8 {
        (i32::from(note) + i32::from(self.octave_steps()) * 12).clamp(0, 127) as u8
    }

    /// Starts the resonance voices of a strike of `note`, after its own voices.
    ///
    /// `gain` is the caller's gain of the strike (keyboard zone crossfade): the partial voices
    /// take it, and a held key's voice takes the gain of that key's own strike.
    pub(super) fn start_resonance_voices(&mut self, note: u8, velocity: u8, gain: f32) {
        self.strike_gain[usize::from(note.min(127))] = gain;
        if !self.resonance_voices_active()
            || !self.effective_string_res()
            || self.damper_pedal_down
            || self.damper_half
        {
            return;
        }
        let (Some(sound), Some(tables)) = (self.sound.clone(), self.resonance_tables.clone())
        else {
            return;
        };
        let Some(model) = sound.firmware_level.as_ref() else {
            return;
        };
        if !model.has_string_res() {
            return;
        }
        let top = model.first_undamped_key();
        let mut held: Held = ([(0, 0); 128], 0);
        for n in 0..128u8 {
            let key = self.sounding(n);
            if n != note && self.undamped_keys[usize::from(n)] && key < top {
                held.0[held.1] = (n, key);
                held.1 += 1;
            }
        }
        let held = &held.0[..held.1];
        if held.is_empty() {
            return;
        }
        // As the strike's own voices: the soft pedal lowers the velocity (`soft_pedal.rs`).
        let velocity = if self.soft_pedal_down && self.firmware_soft_pedal {
            soft_pedal::effective_velocity(velocity)
        } else {
            velocity
        };
        self.start_struck_key_voices(&sound, model, &tables, note, velocity, held);
        let v = f32::from(timbre_gain::internal_velocity(velocity) >> 3) / 127.0;
        let held_gain = HELD_GAIN * v * v;
        let rise_ms = tables.partials[0].held_ms;
        let below = self.sounding(note).max(HELD_VOICE_KEY);
        for &(n, key) in held.iter().filter(|(_, key)| *key < below) {
            let Some((record, q23)) =
                model.resonance_stroke(key, HELD_POSITION, HELD_POSITION as i16)
            else {
                continue;
            };
            self.start_resonance_voice(
                &sound,
                Start {
                    note: n,
                    key,
                    record,
                    q23,
                    cents: f32::from(sound.tuning_cents[usize::from(key)]),
                    resonance: self.resonance(
                        None,
                        1 << n,
                        held_gain * self.strike_gain[usize::from(n)],
                        rise_ms,
                    ),
                },
            );
        }
    }

    fn resonance(&self, partial: Option<u8>, keys: u128, gain: f32, rise_ms: u32) -> Resonance {
        let target = gain.clamp(0.0, 1.0);
        let samples = (rise_ms as f32 * 1e-3 * self.sample_rate).max(1.0);
        Resonance {
            partial,
            keys,
            target,
            step: target / samples,
        }
    }

    fn start_struck_key_voices(
        &mut self,
        sound: &Arc<NpnoSound>,
        model: &NpnoLevel,
        tables: &ResonanceTables,
        note: u8,
        velocity: u8,
        held: &[(u8, u8)],
    ) {
        let struck = self.sounding(note);
        let mut sums = [(0u32, 0u32, 0u128); PARTIALS];
        for &(n, key) in held {
            let interval = i32::from(key) - i32::from(struck);
            let Some((partial, weight)) = tables.interval(interval) else {
                continue;
            };
            // VERIFIED: 0.25 dB per key, 0 dB at key 60 (table built at boot).
            // Checked by `tools/arm_piano_resonance_voices.py`.
            let by_key = 10.0f64.powf((f64::from(key) - 60.0) / 80.0);
            let sum = &mut sums[partial];
            sum.0 = sum.0.saturating_add((f64::from(weight) * by_key) as u32);
            sum.1 += 1;
            sum.2 |= 1 << n;
        }
        let t = u16::from(self.touch_curve_for(note).velocity_position(velocity));
        let position = struck_position(t);
        // The firmware retargets `[core + 0x35C]` on the timbre mode (`0xC00C07D8`).
        let soft =
            timbre_gain::mode_for_class(Some(model.class()), timbre_gain::raw_of(self.timbre))
                == Some(soft_stroke::SOFT_ACOUSTIC_MODE);
        let offset =
            i32::from(model.res_level_db()) + if soft { level::SOFT_ACOUSTIC_DB } else { 0 };
        let word = level::level_word(self.string_res_gain, offset);
        for (index, &(sum, n, keys)) in sums.iter().enumerate() {
            let partial = tables.partials[index];
            let key = i32::from(struck) + partial.semitones;
            if n == 0 || key > LAST_KEY || key >= i32::from(model.first_undamped_key()) {
                continue;
            }
            let key = key.max(0) as u8;
            let Some((record, q23)) = model.resonance_stroke(key, position, position as i16) else {
                continue;
            };
            let gain = level::struck_gain_q23(sum, n, word) as f32 / extra_voice::Q23_ONE;
            let gain = gain * self.strike_gain[usize::from(note.min(127))];
            let lowest = keys.trailing_zeros() as u8;
            self.start_resonance_voice(
                sound,
                Start {
                    note: lowest,
                    key,
                    record,
                    q23,
                    cents: f32::from(sound.tuning_cents[usize::from(key)]) + partial.cents as f32,
                    resonance: self.resonance(Some(index as u8), keys, gain, partial.struck_ms),
                },
            );
        }
    }

    /// Starts one voice in a free slot, replacing the older voice of the same role.
    fn start_resonance_voice(&mut self, sound: &NpnoSound, start: Start) {
        let Some(stroke) = sound.strokes.get(usize::from(start.record)) else {
            return;
        };
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let same = v.resonance.is_some_and(|r| {
                r.partial == start.resonance.partial && v.sounding_key == start.key
            });
            if same {
                v.releasing = true;
                v.sustained = false;
            }
        }
        let Some(slot) = self.voices.iter().position(|v| !v.active) else {
            return;
        };
        let semitones = f32::from(start.key) - f32::from(stroke.root_key) + start.cents / 100.0;
        let step = f64::from(2.0f32.powf(semitones / 12.0))
            * (f64::from(stroke.sample_rate) / f64::from(self.sample_rate));
        let amp = start.q23 as f32 / extra_voice::Q23_ONE * self.una_corda_scale();
        let pos = self.start_position(Some(usize::from(start.record)), stroke.start_frame as f64);
        self.voices[slot] = PianoVoice {
            active: true,
            note: start.note,
            sounding_key: start.key,
            sample_pos: pos,
            sample_pos_detune: pos,
            sample_step: step,
            sample_step_detune: step,
            amp: amp.clamp(0.0, 1.0),
            env: 1.0,
            gain: 0.0,
            stroke_idx: Some(usize::from(start.record)),
            extra: true,
            resonance: Some(start.resonance),
            serial: self.take_serial(),
            ..PianoVoice::default()
        };
    }

    /// Releases the struck key's voices whose held keys are all up (to the pedal if it is down).
    pub(super) fn release_struck_resonance(&mut self) {
        let mut down = 0u128;
        for (n, &held) in self.undamped_keys.iter().enumerate() {
            down |= u128::from(held) << n;
        }
        for v in &mut self.voices {
            let orphan = v
                .resonance
                .is_some_and(|r| r.is_struck() && r.keys & down == 0);
            if v.active && orphan && !v.releasing {
                if self.damper_pedal_down {
                    v.sustained = true;
                } else {
                    v.releasing = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod position_tests {
    use super::super::touch_curve::TouchCurve;
    use super::struck_position;

    #[test]
    fn struck_position_is_the_arm_law() {
        // (velocity, position the ARM request held), run at velocities 1 to 127.
        for (v, want) in [(1, 209), (20, 180), (64, 127), (100, 93), (127, 75)] {
            let t = u16::from(TouchCurve::Medium.velocity_position(v));
            assert_eq!(struck_position(t), want, "velocity {v}");
        }
    }
}

#[cfg(test)]
mod tests;
