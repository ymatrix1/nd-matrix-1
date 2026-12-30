//! A Mono or Legato key that takes over a sounding voice without a Legato tie (on by default,
//! `--legacy-synth-mono-restart`, `docs/research/synth-voice-mode.md` section 3).

use super::*;

impl SynthLayer {
    /// Whether voice `i` takes the new key in place instead of starting over.
    ///
    /// VERIFIED (run, full machine, v1.66, `tools/synth_mono_restart.py`,
    /// `docs/research/data/synth-mono-restart.csv`): in plain Mono an overlapping key, and the
    /// return to a held key, send the amp, filter and oscillator envelopes back to attack from
    /// their current level; so does a key struck while the voice still releases, in Mono and
    /// Legato. Checked by `the_full_machine_readings_show_the_restart` (the readings) and
    /// `the_engine_restarts_as_the_full_machine_does` (the port).
    /// Analog, FM and Wavetable layers were run. ASSUMED: sample layers (not run) and arpeggiator
    /// steps keep the fresh voice. The engine's decay-only `mod_env` (placeholder FM and the
    /// mirrored filter envelope) is left running: it has no attack, so a restart would be a step.
    pub(super) fn restarts_in_place(&self, i: usize) -> bool {
        let v = &self.voices[i];
        self.mono_restart
            && self.mono
            && v.active
            && !v.retired
            && self.osc_mode != SynthOscMode::Sample
            && !self.arp_consumes_notes()
    }
}

impl SynthVoice {
    /// Sends every envelope back to its attack stage and keeps its level.
    pub(super) fn restart_envelopes(&mut self) {
        self.gate = true;
        self.key_up = false;
        self.fenv_attack_done = false;
        self.oenv_attack_done = false;
        self.age_sec = 0.0;
        self.strip.restart();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(legato: bool, on: bool) -> SynthLayer {
        let mut s = SynthLayer::new(48_000.0);
        s.mono = true;
        s.legato = legato;
        s.mono_restart = on;
        s.attack_sec = 0.5;
        s.decay_sec = 45.0;
        s.sustain_level = 1.0;
        s.release_sec = 1.0;
        s
    }

    fn run(s: &mut SynthLayer, frames: usize) {
        for _ in 0..frames {
            s.render_frame();
        }
    }

    fn level(s: &SynthLayer) -> f32 {
        let v = s.voices.iter().find(|v| v.active && v.gate);
        v.expect("a gated voice").amp_env
    }

    #[test]
    fn fm_and_wavetable_layers_read_as_the_analog_ones_do() {
        let csv = include_str!("../../../../docs/research/data/synth-mono-restart.csv");
        let amp = |mode: &str, case: &str, tick: &str, column: usize| -> f32 {
            let row = csv.lines().find(|l| {
                let f: Vec<&str> = l.split(',').collect();
                (f[0], f[1], f[2]) == (mode, case, tick)
            });
            row.expect("row")
                .split(',')
                .nth(column)
                .unwrap()
                .parse()
                .unwrap()
        };
        for osc in ["fm", "wave"] {
            let (single, overlap) = (format!("{osc}-single"), format!("{osc}-overlap"));
            // the filter chain: the amp of the FM program sustains at full level
            for tick in ["4000", "4600"] {
                let one = amp("mono", &single, tick, 4);
                assert!(amp("mono", &overlap, tick, 4) > one + 0.1, "{osc}");
                let held = amp("legato", &overlap, tick, 4);
                assert_eq!(held, amp("legato", &single, tick, 4), "{osc}");
            }
            for mode in ["mono", "legato"] {
                let tail = amp(mode, &format!("{osc}-released"), "6500", 3);
                let again = amp(mode, &format!("{osc}-restruck"), "6500", 3);
                assert!(again > tail, "{mode} {osc}");
            }
        }
    }

    #[test]
    fn the_full_machine_readings_show_the_restart() {
        let csv = include_str!("../../../../docs/research/data/synth-mono-restart.csv");
        let amp = |mode: &str, case: &str, tick: &str| -> f32 {
            let row = csv.lines().find(|l| {
                let f: Vec<&str> = l.split(',').collect();
                (f[0], f[1], f[2]) == (mode, case, tick)
            });
            row.expect("row")
                .split(',')
                .nth(3)
                .unwrap()
                .parse()
                .unwrap()
        };
        for tick in ["4000", "4600"] {
            assert!(amp("mono", "overlap", tick) > amp("mono", "single", tick) + 0.02);
            assert_eq!(
                amp("legato", "overlap", tick),
                amp("legato", "single", tick)
            );
        }
        for mode in ["mono", "legato"] {
            // released at 6000, struck again at 6300: no drop, then a rise
            let tail = amp(mode, "released", "6500");
            let again = amp(mode, "restruck", "6500");
            assert!(again > tail && again < tail + 0.05, "{mode}");
        }
        assert!(amp("mono", "return", "5620") > amp("mono", "overlap", "5400") + 0.02);
        assert!(amp("legato", "return", "5620") < amp("legato", "overlap", "5400"));
    }

    /// The amp level around a second key, against the level of the first key alone.
    #[test]
    fn the_engine_restarts_as_the_full_machine_does() {
        for legato in [false, true] {
            // detached: released, then struck again while it still sounds
            let mut s = layer(legato, true);
            s.note_on(60, 100);
            run(&mut s, 12_000);
            let held = level(&s);
            s.note_off(60);
            run(&mut s, 2_400);
            let tail = s.voices.iter().find(|v| v.active).unwrap().amp_env;
            assert!(tail > 0.05 && tail < held);
            s.note_on(64, 100);
            run(&mut s, 64);
            assert!(level(&s) >= tail, "{legato}: from the current level");
            assert!(level(&s) < tail + 0.05, "{legato}: not a jump");
        }
        // overlapping: plain Mono restarts, Legato does not move the envelope
        let decayed = |legato: bool| {
            let mut s = layer(legato, true);
            s.attack_sec = 0.001;
            s.decay_sec = 0.5;
            s.sustain_level = 0.2;
            s.note_on(60, 100);
            run(&mut s, 12_000);
            let before = level(&s);
            s.note_on(64, 100);
            run(&mut s, 480);
            (before, level(&s))
        };
        let (before, after) = decayed(false);
        assert!(after > before + 0.2, "{before} {after}");
        let (before, after) = decayed(true);
        assert!(after <= before, "{before} {after}");
    }

    #[test]
    fn the_return_to_a_held_key_restarts_in_plain_mono() {
        let mut s = layer(false, true);
        s.attack_sec = 0.001;
        s.decay_sec = 0.5;
        s.sustain_level = 0.2;
        s.note_on(60, 100);
        s.note_on(64, 100);
        run(&mut s, 12_000);
        let before = level(&s);
        s.note_off(64);
        run(&mut s, 480);
        assert!(level(&s) > before + 0.2);
    }

    #[test]
    fn the_restart_keeps_the_voice_and_its_oscillator() {
        let mut s = layer(false, true);
        s.note_on(60, 100);
        run(&mut s, 1_000);
        let index = s.voices.iter().position(|v| v.active).unwrap();
        let (born, level_before) = (s.voices[index].born, s.voices[index].amp_env);
        s.note_on(72, 50);
        let v = &s.voices[index];
        assert_eq!((v.born, v.amp_env, v.note), (born, level_before, 72));
        assert!((v.velocity - 50.0 / 127.0).abs() < 1e-6);
    }

    #[test]
    fn the_opt_out_starts_a_fresh_voice() {
        let mut s = layer(false, false);
        s.note_on(60, 100);
        run(&mut s, 12_000);
        s.note_on(64, 100);
        assert!(level(&s) <= 0.01);
    }
}
