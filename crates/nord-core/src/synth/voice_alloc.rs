//! Voice allocation: note on/off, mono/legato, note priority, glide and pitch offsets.

use super::sample_follow;
use super::sample_unison;
use super::*;

impl SynthLayer {
    /// Triggers a note on across the polyphonic voice allocator or records in arpeggiator list.
    pub fn note_on(&mut self, note: u8, velocity: u8) {
        self.note_on_with_gain(note, velocity, 1.0);
    }

    pub fn note_on_with_gain(&mut self, note: u8, velocity: u8, gain: f32) {
        let note_idx = (note as usize).min(127);
        self.on_key_down(note_idx);
        // after `on_key_down`: KB Hold has dropped the latched chord a new key replaces
        let first_of_chord = !self.held_keys.contains(&true);
        self.held_keys[note_idx] = true;
        self.held_velocities[note_idx] = velocity.clamp(1, 127);
        self.held_gains[note_idx] = gain.clamp(0.0, 1.0);
        self.press_order
            .press(note_idx, velocity.clamp(1, 127), self.age_frame);

        if self.arp_consumes_notes() {
            if first_of_chord {
                self.play_late_key(note_idx as u8);
            }
            return;
        }

        if self.mono {
            let blocked = match self.note_priority {
                NotePriority::Off => false,
                NotePriority::Lo => (0..note_idx).any(|n| self.held_keys[n]),
                NotePriority::Hi => ((note_idx + 1)..128).any(|n| self.held_keys[n]),
            };
            if blocked {
                return;
            }
        }

        self.trigger_voice(note, velocity, gain);
    }

    /// Octave shift a new note plays. With `octave_fw_limit` the ARM's limit of +/-2.
    ///
    /// VERIFIED (run, unsplit program): the key-down words of stored octaves -6, -3 and -2 are equal
    /// (-24 semitones), as are 2, 3 and 6 (+24), see `docs/research/synth-octave-limit.md`.
    /// The limit in the engine: `the_firmware_octave_limit_is_opt_in_and_stops_at_two`.
    fn sounding_octave(&self) -> i8 {
        let limit = if self.octave_fw_limit { 2 } else { 3 };
        self.octave_offset.clamp(-limit, limit)
    }

    pub(super) fn trigger_voice(&mut self, note: u8, velocity: u8, gain: f32) {
        if self.record_arp_on(note, velocity) {
            return;
        }
        // Sample No Dyn: the zone and the level may see different velocities (`sample_dyn.rs`).
        let key_velocity = velocity;
        let (velocity, zone_velocity) = if self.osc_mode == SynthOscMode::Sample {
            (
                self.sample_dyn_velocity(velocity),
                self.sample_zone_velocity(velocity),
            )
        } else {
            (velocity, None)
        };
        let zone_velocity = zone_velocity.map(|v| v.clamp(1, 127));
        let vel_norm = f32::from(velocity.clamp(1, 127)) / 127.0;
        let octave = self.sounding_octave();
        let oct = f32::from(octave);
        let freq =
            440.0 * 2.0f32.powf((f32::from(note) - 69.0) / 12.0 + oct + self.pitch_cents / 1200.0);

        // Mono: one voice; others are released. Legato keeps envelopes running.
        let mut legato_hit = false;
        let mono_idx = if self.mono {
            let keep = self
                .voices
                .iter()
                .position(|v| v.active && v.gate)
                .or_else(|| self.voices.iter().position(|v| v.active));
            for (i, v) in self.voices.iter_mut().enumerate() {
                if Some(i) != keep && v.active {
                    v.gate = false;
                }
            }
            // A voice that still reads a replaced bank cannot take the new note.
            legato_hit =
                self.legato && keep.is_some_and(|i| self.voices[i].gate && !self.voices[i].retired);
            keep
        } else {
            None
        };

        // Mono glides on every note; Legato only glides between overlapping notes.
        let glide_allowed = self.mono && (!self.legato || legato_hit);
        let fw_rate = self.fw_glide();
        // The firmware law starts from the pitch the mono voice has now, which during a glide is
        // not the previous note's pitch. The default law keeps starting from the previous note.
        let sounding_hz = mono_idx
            .filter(|&i| fw_rate.is_some() && self.voices[i].active)
            .map(|i| self.voices[i].freq_hz);
        let glide_from = if self.glide_sec > 0.0 && self.last_freq_hz > 0.0 && glide_allowed {
            sounding_hz.unwrap_or(self.last_freq_hz)
        } else {
            freq
        };
        self.last_freq_hz = freq;

        if legato_hit {
            if let Some(i) = mono_idx {
                let v = &mut self.voices[i];
                v.key_up = false;
                v.note = note;
                v.octave = octave;
                if self.fw_vibrato_law {
                    // The DSP restarts the DLY fade on every change of the sounding note.
                    v.age_sec = 0.0;
                }
                v.glide_rate = fw_rate.map_or(0.0, |r| r.for_move(v.freq_hz, freq));
                v.target_freq_hz = freq;
                if self.glide_sec <= 0.0 {
                    v.freq_hz = freq;
                }
                return;
            }
        }

        // Nothing to play: no voice, so nothing of the shared pool is taken or cut. A Mono voice
        // this note would have taken over ends.
        if self.starts_no_voice(self.sample_key(note, octave), zone_velocity) {
            if let Some(i) = mono_idx {
                self.kill_voice(i);
            }
            return;
        }

        if let Some(i) = mono_idx.filter(|&i| self.restarts_in_place(i)) {
            let amp_attack = self.new_strip_voice(super::fw_velocity::key_byte(vel_norm));
            let v = &mut self.voices[i];
            v.restart_envelopes();
            v.strip.amp_attack_b = amp_attack.amp_attack_b;
            v.note = note;
            v.octave = octave;
            v.velocity = vel_norm;
            v.gain_target = gain.clamp(0.0, 1.0);
            v.freq_hz = glide_from;
            v.target_freq_hz = freq;
            v.glide_rate = fw_rate.map_or(0.0, |r| r.for_move(glide_from, freq));
            return;
        }

        // Find existing note voice to re-trigger, or first inactive voice, or steal oldest/quietest
        let limit = self.voice_limit();
        let born = self.note_age();
        let idx = mono_idx
            // The ARM gives every key strike a new voice and the old one keeps sounding
            // (`docs/research/synth-voice-pool.md`): the pool and `firmware_restrike` do that.
            // Arpeggiator steps keep the reuse, as which step takes a new voice is not settled.
            .or_else(|| {
                (self.arp_consumes_notes() || !(self.firmware_restrike || self.pooled()))
                    .then(|| {
                        self.voices[..limit]
                            .iter()
                            .position(|v| v.active && v.note == note)
                    })
                    .flatten()
            })
            .or_else(|| self.voices[..limit].iter().position(|v| !v.active))
            .unwrap_or_else(|| {
                if self.pooled() {
                    return self.pool_victim().map_or(0, |(_, i)| i);
                }
                // Steal voice with lowest amp envelope
                self.voices[..limit]
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        a.amp_env
                            .partial_cmp(&b.amp_env)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            });

        // Opt-in `fw_fm_voice`: a fresh phase state and resampler for `self.fw_fm_program` (the
        // layer-constant table and words, built once by the decoded-layer import, not duplicated
        // here, TD-05); `render.rs` calls `inputs_at` every sample with the full pitch chain
        // (octave, cents, glide, vibrato, bend) instead of just this note-on frequency.
        let fw_fm = (self.osc_mode == SynthOscMode::Fm && self.fw_fm_voice)
            .then_some(())
            .and(self.fw_fm_program.as_ref())
            .map(|p| {
                if !self.fm_note_phases {
                    return FmVoiceStream::new(p.ty);
                }
                // Unison: the DSP gets no flags and no offsets, every operator runs free.
                let phases = if self.unison == 0 {
                    p.note_phases(idx)
                } else {
                    Default::default()
                };
                let slot = &self.voices[idx];
                FmVoiceStream::note_on(p.ty, slot.fw_fm.as_ref(), slot.active, &phases)
            });

        let key = self.sample_key(note, octave);
        let (semis, cents) = self.sample_tune();
        // Glide, legato and vibrato follow the voice (`sample_follow.rs`); Mono and Legato start
        // on the octave slot of the pitch they start from.
        let sample_follow = if self.sample_pitch_fw {
            let ladder = (self.mono && self.sample_slots_fw).then_some(sample_follow::Ladder {
                key,
                semis,
                cents,
                velocity: zone_velocity,
                fast_atk: self.sample_dynamics.fast_atk(),
                slot: 0,
            });
            sample_follow::SampleFollow::new(freq, glide_from, ladder).with_key(key)
        } else {
            Default::default()
        };
        let (sample_zone_idx, sample_step, sample_start) = if let Some(sound) = &self.sample_sound {
            if let Some(z_idx) = sound.zone_for(sample_follow.zone_key(key), zone_velocity) {
                let zone = &sound.zones[z_idx];
                let step = if self.sample_pitch_fw {
                    crate::sinc::step_join::output_step(
                        i32::from(key) + semis,
                        i32::from(zone.root_key),
                        sound.tuned_rate(zone),
                        f64::from(self.sample_rate),
                    )
                } else {
                    let semis = 2.0f64.powf((f64::from(note) - f64::from(zone.root_key)) / 12.0);
                    (f64::from(zone.sample_rate) / f64::from(self.sample_rate)) * semis
                };
                // The PITCH / FINE tune (`pitch_cents`) shifts the sounding pitch, not the zone
                // choice (audit G28). So does the layer octave by default; with `sample_pitch_fw`
                // it is already in `key`, and the whole semitones of the tune in the entry.
                let octaves = if self.sample_pitch_fw { 0.0 } else { oct };
                (
                    Some(z_idx),
                    step * f64::from(octaves + cents / 1200.0).exp2(),
                    self.sample_dyn_start(zone),
                )
            } else {
                (None, 1.0, 0.0)
            }
        } else {
            (None, 1.0, 0.0)
        };

        // Unison on the sample's neighbouring zones (`sample_unison.rs`), each from its own start.
        let zone_key = sample_follow.zone_key(key);
        let (sample_unison, uni_sample_pos) = self.sample_unison_start(
            sample_unison::UnisonNote {
                key: zone_key,
                pitch_key: i32::from(key) + semis,
                velocity: zone_velocity,
                level: self.unison,
                rate: self.sample_rate,
            },
            sample_start,
        );

        // The engine's channel for this note (`voice_channels.rs`), else the slot is the channel.
        let channel = self.next_channel.take();
        let at_channel = channel.map_or(idx, |c| c.channel);
        let channel_phases = channel.and_then(|c| self.channel_phases(c));
        if channel.is_some() {
            self.channel_slot = Some(idx);
        }

        if self.stage_unison {
            self.uni_stages[idx] = std::array::from_fn(|k| {
                let mut state = self.new_stage_state(at_channel);
                // Each lane and oscillator runs its own noise generator. VERIFIED (run): lane x
                // starts at 3 and lane y at 4 (`DM(0xB2EF9 / 0xB2EFA)`); ASSUMED for the second
                // oscillator (`synth-stage-unison.md`, "Noise stages").
                // Check: `the_noise_lane_seeds_are_the_image_words`.
                state.noise = super::fw_stages::NOISE_SEED + 1 + k as u32;
                state
            });
        }
        // EMPIRICAL: LLE PURE square and saw unison notes start coherent
        // (`synth-unison-phase.md`, `tools/synth_unison_phase.py`). The single-oscillator stage
        // lanes of `--synth-stage-unison` read the same phases without the OS update file (ASSUMED);
        // with it `lane_phases.rs` replaces them. MULTI and SUPER
        // keep their channel tables. ANALOG only: the other modes were not measured.
        // EMPIRICAL: the FM Unison copies (`--synth-fm-unison`) match the LLE width only when they
        // start in phase (`synth-fm-unison.md`, "Start phases").
        let fm_copies = self.osc_mode == SynthOscMode::Fm && self.fm_unison;
        let analog_sync = self.unison_sync && self.osc_mode == SynthOscMode::Analog;
        let uni_phase = if analog_sync || fm_copies {
            [0.0; 4]
        } else {
            UNISON_START_PHASES
        };
        self.stage_rings[idx] = Default::default();
        self.sample_vel_state[idx] = Default::default();
        // With the OS update file the stage lanes keep the channel's phases instead
        // (`lane_phases.rs`), whatever `unison_sync` says.
        let mut lane_run = self.voices[idx].lane_run;
        let start = match channel_phases {
            Some(phases) => Some(phases),
            None => self.lane_start(idx),
        };
        let uni_phase = match start {
            Some(phases) => {
                lane_run.at = if channel.is_some() {
                    self.age_frame
                } else {
                    self.lane_clock
                };
                phases
            }
            None => uni_phase,
        };
        self.sample_slot_reads[idx] = Default::default();
        self.voices[idx] = SynthVoice {
            born,
            key_up: false,
            retired: false,
            reads_bank: self.osc_mode == SynthOscMode::Sample && sample_zone_idx.is_some(),
            active: true,
            gate: true,
            note,
            octave,
            velocity: vel_norm,
            pan: self.perf.voice_pan,
            gain: gain.clamp(0.0, 1.0),
            gain_target: gain.clamp(0.0, 1.0),
            gain_state: self.voices[idx].gain_state,
            freq_hz: glide_from,
            target_freq_hz: freq,
            glide_rate: fw_rate.map_or(0.0, |r| r.for_move(glide_from, freq)),
            fenv: 0.0,
            fenv_attack_done: false,
            oenv: 0.0,
            oenv_attack_done: false,
            age_sec: 0.0,
            uni_phase,
            lane_run,
            uni_supersaw: [SUPERSAW_PHASE_INITS; 4],
            phase: channel_phases.map_or(0.0, |p| p[0]),
            mod_phase: 0.0,
            op3_phase: 0.0,
            mod_feedback_state: 0.0,
            fm_uni: Default::default(),
            mod_env: 1.0,
            supersaw_phases: SUPERSAW_PHASE_INITS,
            stage: self.new_stage_state(at_channel),
            amp_env: 0.01,
            filter: self.voices[idx].filter,
            filter_right: self.voices[idx].filter_right,
            fw_filter: self.voices[idx].fw_filter,
            fw_filter_right: self.voices[idx].fw_filter_right,
            fw_memo: self.voices[idx].fw_memo,
            strip: self.new_strip_voice(super::fw_velocity::key_byte(vel_norm)),
            sample_zone_idx,
            sample_pos: sample_start,
            uni_sample_pos,
            loop_heads: Default::default(),
            sample_fade_in: self.sample_fade_in(sample_zone_idx),
            string_release: self.string_release(note, octave),
            sample_step,
            sample_follow,
            sample_unison,
            sample_lp_state: 0.0,
            sample_lp_state_right: 0.0,
            sample_level: 1.0,
            sample_map_law: false,
            sample_eq: self.sample_voice_eq(i32::from(note) + 12 * i32::from(octave), key_velocity),
            sample_vel: self
                .sample_voice_vel_filter(i32::from(note) + 12 * i32::from(octave), key_velocity),
            fw_fm,
        };
        self.voices[idx].latch_sample_level(
            self.sample_sound.as_deref(),
            i32::from(note) + 12 * i32::from(octave),
            self.sample_map_gain,
        );
    }

    /// Releases a held note across the polyphonic voices.
    pub fn note_off(&mut self, note: u8) {
        let note_idx = (note as usize).min(127);
        self.perf.phys_keys[note_idx] = false;
        if self.hold_active() {
            // KB Hold: the key stays logically held until a new chord replaces it.
            self.perf.hold_latched = true;
            return;
        }
        self.held_keys[note_idx] = false;

        if self.arp_consumes_notes() {
            self.release_carried(note);
            return;
        }

        if self.mono {
            // Fall back to a remaining key when the sounding key is released (Lo = lowest, else highest;
            // priority Off under `mono_return_law`: the previously pressed one, `press_order.rs`).
            let last_note = self.mono_return_law && self.note_priority == NotePriority::Off;
            let fallback = if self.note_priority == NotePriority::Lo {
                (0..128usize).find(|&n| self.held_keys[n])
            } else if last_note {
                self.press_order.latest_held(&self.held_keys)
            } else {
                (0..128usize).rev().find(|&n| self.held_keys[n])
            };
            // Lo and Hi try that one key only, and only inside the window (`press_order.rs`).
            let fallback = fallback.filter(|&n| {
                !self.mono_hold_window
                    || self.note_priority == NotePriority::Off
                    || self
                        .press_order
                        .within_hold_window(n, self.age_frame, self.sample_rate)
            });
            if let Some(n) = fallback {
                if self
                    .voices
                    .iter()
                    .any(|v| v.active && v.gate && v.note == note)
                {
                    let velocity = if last_note {
                        self.press_order.last_velocity()
                    } else {
                        self.held_velocities[n]
                    };
                    self.trigger_voice(n as u8, velocity, self.held_gains[n]);
                }
                return;
            }
        }

        for v in &mut self.voices {
            if v.active && v.note == note {
                v.gate = false;
            }
        }
    }

    /// Releases the voices of `note` the arpeggiator did not start: they were sounding when it
    /// took the keys over (a program change or the arpeggiator switched on), so only the key
    /// release can end them. Its own notes are left to [`Self::release_arp_notes`].
    fn release_carried(&mut self, note: u8) {
        let arp_owns = self.arp_active_notes.contains(&Some(note));
        for v in &mut self.voices {
            if v.active && v.note == note && (v.retired || !arp_owns) {
                v.gate = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_util::*;
    use super::*;

    #[test]
    fn the_restrike_switch_gives_each_strike_its_own_voice() {
        for on in [false, true] {
            let mut synth = SynthLayer::new(48_000.0);
            // the pool gives each strike a voice by itself
            synth.set_fw_voice_pool(false);
            synth.firmware_restrike = on;
            synth.note_on(60, 100);
            synth.note_off(60);
            synth.note_on(60, 100);
            let of_note =
                |s: &SynthLayer| s.voices.iter().filter(|v| v.active && v.note == 60).count();
            assert_eq!(of_note(&synth), if on { 2 } else { 1 }, "switch {on}");
            synth.note_off(60);
            assert!(synth.voices.iter().all(|v| !v.gate), "switch {on}");
        }
    }

    #[test]
    fn unison_decorrelates_stereo_and_off_is_mono_identical() {
        let mut off = SynthLayer::new(48_000.0);
        off.note_on(60, 100);
        let frames = render_n(&mut off, 4000);
        assert!(frames.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));

        let mut uni = SynthLayer::new(48_000.0);
        uni.unison = 3;
        uni.note_on(60, 100);
        let frames = render_n(&mut uni, 4000);
        let diff: f32 = frames.iter().map(|f| (f[0] - f[1]).abs()).sum();
        assert!(diff > 1.0, "unison L/R should differ, diff={diff}");
        assert!(frames.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
    }

    /// Hann-windowed single-bin DFT magnitude of `x` at `freq` Hz.
    fn bin_magnitude(x: &[f32], rate: f32, freq: f32) -> f32 {
        let n = x.len() as f32;
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / (n - 1.0)).cos();
            let ph = f64::from(std::f32::consts::TAU * freq * i as f32 / rate);
            re += f64::from(v * w) * ph.cos();
            im -= f64::from(v * w) * ph.sin();
        }
        (re * re + im * im).sqrt() as f32
    }

    #[test]
    fn unison_sync_starts_the_analog_voices_in_phase() {
        let start = |sync, mode| {
            let mut s = SynthLayer::new(48_000.0);
            s.osc_mode = mode;
            s.unison = 3;
            s.unison_sync = sync;
            s.note_on(60, 100);
            s.voices.iter().find(|v| v.active).unwrap().uni_phase
        };
        assert_eq!(start(false, SynthOscMode::Analog), UNISON_START_PHASES);
        assert_eq!(start(true, SynthOscMode::Analog), [0.0; 4]);
        assert_eq!(start(true, SynthOscMode::Wavetable), UNISON_START_PHASES);
    }

    #[test]
    fn unison_partner_voices_land_on_the_measured_cents_and_channels() {
        use crate::synth::{SynthOscMode, VaWaveform};
        use crate::synth_tables::{UNISON_VOICES, UNISON_VOICE_COUNT, UNISON_WEAK_CHANNEL_GAIN};
        let rate = 48_000.0f32;
        let f0 = 1760.0f32; // MIDI 93
        for level in 1..=3u8 {
            let mut s = SynthLayer::new(rate);
            // the Drive stage (default on) would mix the partials measured here
            s.fw_filter_drive = false;
            s.osc_mode = SynthOscMode::Analog;
            s.waveform = VaWaveform::Sine;
            s.filter_on = false;
            s.attack_sec = 0.0005;
            s.decay_sec = 45.0;
            s.sustain_level = 1.0;
            s.unison = level;
            s.note_on(93, 127);
            render_n(&mut s, 4800);
            let frames = render_n(&mut s, 120_000);
            let left: Vec<f32> = frames.iter().map(|f| f[0]).collect();
            let right: Vec<f32> = frames.iter().map(|f| f[1]).collect();
            let n = UNISON_VOICE_COUNT[usize::from(level)];
            let mut strongs = Vec::new();
            for voice in &UNISON_VOICES[usize::from(level)][..n] {
                let f = f0 * voice.ratio;
                let (ml, mr) = (
                    bin_magnitude(&left, rate, f),
                    bin_magnitude(&right, rate, f),
                );
                let (strong, weak) = if voice.strong_left {
                    (ml, mr)
                } else {
                    (mr, ml)
                };
                assert!(strong > weak, "level {level} ratio {}", voice.ratio);
                let leak = weak / strong;
                assert!(
                    (leak - UNISON_WEAK_CHANNEL_GAIN).abs() < 0.06,
                    "level {level} ratio {} leak {leak}",
                    voice.ratio
                );
                strongs.push(strong);
            }
            let max = strongs.iter().cloned().fold(0.0f32, f32::max);
            let min = strongs.iter().cloned().fold(f32::MAX, f32::min);
            assert!(
                min > 0.8 * max,
                "level {level}: voices must have equal level"
            );
            if level != 2 {
                // No centre voice (levels 1 and 3 keep every partner at least 2 cents away).
                let centre = bin_magnitude(&left, rate, f0).max(bin_magnitude(&right, rate, f0));
                assert!(
                    centre < 0.25 * max,
                    "level {level}: centre {centre} vs {max}"
                );
            }
        }
    }

    #[test]
    fn mono_legato_keeps_single_voice_and_glide_slews_pitch() {
        let mut s = SynthLayer::new(48_000.0);
        s.mono = true;
        s.legato = true;
        s.glide_sec = 0.05; // seconds per octave
        s.note_on(60, 100);
        render_n(&mut s, 100);
        s.note_on(72, 100);
        assert_eq!(s.voices.iter().filter(|v| v.active).count(), 1);
        let v = s.voices.iter().find(|v| v.active).unwrap();
        assert_eq!(v.note, 72);
        let start = v.freq_hz;
        render_n(&mut s, 12_000);
        let v = s.voices.iter().find(|v| v.active).unwrap();
        let target = 440.0 * 2.0f32.powf(3.0 / 12.0);
        assert!(start < target * 0.6, "glide must start near old pitch");
        assert!((v.freq_hz - target).abs() < target * 0.01);
    }

    #[test]
    fn mono_note_off_falls_back_to_held_key() {
        let mut s = SynthLayer::new(48_000.0);
        s.mono = true;
        s.note_on(60, 100);
        s.note_on(64, 100);
        s.note_off(64);
        let v = s.voices.iter().find(|v| v.active && v.gate).unwrap();
        assert_eq!(v.note, 60);
    }

    #[test]
    fn octave_offset_shifts_frequency() {
        let mut s = SynthLayer::new(48_000.0);
        s.octave_offset = -1;
        s.note_on(69, 100);
        let v = s.voices.iter().find(|v| v.active).unwrap();
        assert!((v.target_freq_hz - 220.0).abs() < 0.01);
    }

    #[test]
    fn note_priority_lo_and_hi_ignore_keys_on_the_wrong_side() {
        let mut lo = SynthLayer::new(48_000.0);
        lo.mono = true;
        lo.note_priority = NotePriority::Lo;
        lo.note_on(60, 100);
        lo.note_on(72, 100); // higher than held lowest: ignored
        assert_eq!(
            lo.voices.iter().find(|v| v.active && v.gate).unwrap().note,
            60
        );
        lo.note_on(48, 100); // lower: takes over
        assert_eq!(
            lo.voices.iter().find(|v| v.active && v.gate).unwrap().note,
            48
        );

        let mut hi = SynthLayer::new(48_000.0);
        hi.mono = true;
        hi.note_priority = NotePriority::Hi;
        hi.note_on(60, 100);
        hi.note_on(48, 100); // lower than held highest: ignored
        assert_eq!(
            hi.voices.iter().find(|v| v.active && v.gate).unwrap().note,
            60
        );
        hi.note_on(72, 100);
        assert_eq!(
            hi.voices.iter().find(|v| v.active && v.gate).unwrap().note,
            72
        );

        // Lo falls back to the lowest remaining key on release.
        let mut lo2 = SynthLayer::new(48_000.0);
        lo2.mono = true;
        lo2.note_priority = NotePriority::Lo;
        lo2.note_on(48, 100);
        lo2.note_on(60, 100); // ignored but held
        lo2.note_on(72, 100);
        lo2.note_off(48);
        assert_eq!(
            lo2.voices.iter().find(|v| v.active && v.gate).unwrap().note,
            60
        );
    }

    #[test]
    fn legato_glides_only_between_overlapping_notes_and_mono_always() {
        let mut leg = SynthLayer::new(48_000.0);
        leg.mono = true;
        leg.legato = true;
        leg.glide_sec = 0.5;
        leg.note_on(60, 100);
        render_n(&mut leg, 50);
        leg.note_off(60);
        render_n(&mut leg, 50);
        leg.note_on(72, 100); // not overlapping: no glide
        let v = leg.voices.iter().find(|v| v.active && v.gate).unwrap();
        assert!((v.freq_hz - v.target_freq_hz).abs() < 1e-3);

        let mut mono = SynthLayer::new(48_000.0);
        mono.mono = true;
        mono.glide_sec = 0.5;
        mono.note_on(60, 100);
        render_n(&mut mono, 50);
        mono.note_off(60);
        mono.note_on(72, 100);
        let v = mono.voices.iter().find(|v| v.active && v.gate).unwrap();
        assert!(
            v.freq_hz < v.target_freq_hz * 0.6,
            "mono glides from the old pitch"
        );
    }

    #[test]
    fn glide_is_constant_rate_so_two_octaves_take_twice_as_long() {
        let time_for = |hi_note: u8| {
            let mut s = SynthLayer::new(48_000.0);
            s.glide_law = false; // the firmware law (D1314) scales the speed with the interval
            s.mono = true;
            s.legato = true;
            s.glide_sec = 0.1;
            s.note_on(48, 100);
            render_n(&mut s, 10);
            s.note_on(hi_note, 100);
            let target = 440.0 * 2.0f32.powf((f32::from(hi_note) - 69.0) / 12.0);
            samples_until_freq(&mut s, target)
        };
        let one = time_for(60) as f32;
        let two = time_for(72) as f32;
        assert!((two / one - 2.0).abs() < 0.1, "one={one} two={two}");
    }

    #[test]
    fn pitch_cents_shift_the_target_frequency() {
        let mut s = SynthLayer::new(48_000.0);
        s.pitch_cents = 1200.0;
        s.note_on(69, 100);
        let v = s.voices.iter().find(|v| v.active).unwrap();
        assert!((v.target_freq_hz - 880.0).abs() < 0.05);
    }

    #[test]
    fn the_firmware_octave_limit_is_opt_in_and_stops_at_two() {
        let mut s = SynthLayer::new(48_000.0);
        for (stored, free, limited) in [(3, 3, 2), (-3, -3, -2), (1, 1, 1), (-2, -2, -2)] {
            s.octave_offset = stored;
            s.octave_fw_limit = false;
            assert_eq!(s.sounding_octave(), free);
            s.octave_fw_limit = true;
            assert_eq!(s.sounding_octave(), limited);
        }
        assert!(!SynthLayer::new(48_000.0).octave_fw_limit);
    }
}
