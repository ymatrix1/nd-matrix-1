//! Voice gain de-zipper of the synth DSP (`SY1SY2`): one pole per output frame toward a target
//! that the ARM writes at its control tick (the measured 24 kHz timer, or the legacy 1 kHz).
//!
//! Spec: `docs/specs/synth-engine.md` section 3.2; evidence `docs/research/synth-voice-control.md`
//! section 4 (series `docs/research/data/synth-sy-gain-slew.csv`).
//!
//! Opt-in (`SynthLayer::gain_dezipper`, default off): `v.gain` is the ARM-side target, latched to
//! `gain_target` every control tick (and at note-on); the gain applied to the voice is the state
//! `s' = t + 0.979 (s - t)`, evaluated once per frame.

use super::*;

/// VERIFIED: smoother pole of the SY voice gain, image `b[10] = 0x3F7A9FBE = 0.97899997`; the
/// oracle slew of 80 frames has ratios 0.9789994 .. 0.9790003 (mean 0.97899981), see
/// `docs/research/data/synth-sy-gain-slew.csv`; the engine reproduces the first frames of that
/// series within 2e-6 (`tests::slew_matches_the_oracle_series`). The image word is read by
/// `tests::pole_and_frame_rate_are_the_words_of_the_images`.
pub const SY_GAIN_POLE: f32 = 0.979;

/// VERIFIED: audio frame rate of the SY DSP is 43,402.34 Hz, not 48 kHz: the SY saw fade words
/// `B` and `A` are 5 kHz and 15 kHz divided by 43,402.0 to float32 precision
/// (`hw_saw::tests::fade_constants_are_5_and_15_khz_at_the_dsp_frame_rate`), and the ARM holds the
/// sample-rate literal `0x47298A58` (`docs/research/dsp-frame-rate.md`; at `0xC01BF74C`, same test). The pole is per frame, so
/// 47.1 frames are 1.09 ms.
pub const SY_FRAME_RATE_HZ: f32 = crate::organ::FIRMWARE_FRAME_RATE_HZ as f32;

/// VERIFIED: the ARM timer (irq 22) runs at 24 kHz: Timer0 `PRD34 = 1000` at 24 MHz, checked by
/// `arm_tick_probe.py timers` (`docs/research/data/arm-tick-timers.json`). The gain target is
/// latched at this tick (default since D131, owner approved). ASSUMED: that the ARM writes the
/// target at each timer interrupt; the synth voice words are event driven (once per note-on in the
/// D124 capture) and no firmware task runs at 1 kHz, so the real update instants are unknown, and
/// the tick phase relative to notes is unknown too (`docs/research/arm-tick-timers.md` s5).
/// The rate against the OS image: `the_control_tick_is_the_rate_the_arm_gives_the_timer_set_up`
/// (needs `NS4_WAVE_TABLES`).
pub const CONTROL_TICK_HZ: f32 = 24_000.0;

/// ASSUMED: the pre-D131 1 kHz control tick (the "1 ms" of the capture script, no firmware
/// counterpart), kept behind `--legacy-1khz-tick`.
pub const LEGACY_CONTROL_TICK_HZ: f32 = 1_000.0;

/// Per-frame pole at engine rate `fs`: the hardware pole stretched to the same time constant,
/// `0.979^(43402.34 / fs)` (`0.979` at the SY frame rate).
#[inline]
pub fn gain_pole_for(fs: f32) -> f32 {
    SY_GAIN_POLE.powf(SY_FRAME_RATE_HZ / fs)
}

impl SynthVoice {
    /// One smoothing step toward `gain_target`; returns the new applied gain.
    #[inline]
    pub(super) fn smoothed_gain(&mut self, pole: f32) -> f32 {
        self.gain_state = self.gain_target + pole * (self.gain_state - self.gain_target);
        self.gain_state
    }
}

impl SynthLayer {
    /// Advances the control tick; on each tick every voice's target takes its current `gain`.
    #[inline]
    pub(super) fn control_tick(&mut self) {
        self.ctrl_counter += 1;
        let hz = if self.measured_tick {
            CONTROL_TICK_HZ
        } else {
            LEGACY_CONTROL_TICK_HZ
        };
        let period = crate::exact_round::round(self.sample_rate / hz).max(1.0) as u32;
        if self.ctrl_counter >= period {
            self.ctrl_counter = 0;
            for v in &mut self.voices {
                v.gain_target = v.gain;
            }
        }
    }

    /// Changes the gain of every sounding voice on `note` (the ARM writing a new target); with the
    /// de-zipper on the applied gain follows at the next control tick through the smoother.
    pub fn set_voice_gain(&mut self, note: u8, gain: f32) {
        let gain = gain.clamp(0.0, 1.0);
        self.held_gains[usize::from(note.min(127))] = gain;
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.active && v.note == note)
        {
            v.gain = gain;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pole_is_the_hardware_value_at_the_frame_rate_and_keeps_the_time_constant() {
        assert!((gain_pole_for(SY_FRAME_RATE_HZ) - 0.979).abs() < 1e-7);
        // same time constant in seconds: tau = -1 / (fs ln pole)
        let tau = |fs: f32| -1.0 / (fs * gain_pole_for(fs).ln());
        assert!((tau(96_000.0) - tau(48_000.0)).abs() / tau(48_000.0) < 1e-4);
        assert!((tau(44_100.0) - tau(48_000.0)).abs() / tau(48_000.0) < 1e-4);
        assert!((tau(48_000.0) * 1000.0 - 1.083).abs() < 0.01); // ms: 47.1 frames at 43.4 kHz
    }

    #[test]
    fn slew_matches_the_oracle_series() {
        // docs/research/data/synth-sy-gain-slew.csv: state 0.9895, 0.97922045, 0.9691568, ...
        let mut v = SynthVoice {
            gain_state: 1.0,
            gain_target: 0.5,
            ..SynthVoice::default()
        };
        let want = [0.9895, 0.97922045, 0.9691568, 0.95930445];
        for w in want {
            let s = v.smoothed_gain(SY_GAIN_POLE);
            assert!((s - w).abs() < 2e-6, "{s} vs {w}");
        }
    }

    #[test]
    fn step_response_has_the_documented_time_constant_at_48k_and_96k() {
        for fs in [48_000.0f32, 96_000.0] {
            let mut s = SynthLayer::new(fs);
            s.gain_dezipper = true;
            s.note_on(60, 100);
            for _ in 0..(fs as usize / 10) {
                s.render_frame();
            }
            let i = s.voices.iter().position(|v| v.active).unwrap();
            assert!((s.voices[i].gain_state - 1.0).abs() < 1e-3);
            s.set_voice_gain(60, 0.0);
            // the target latches within one control period, then the state falls with tau
            let mut n_e = None;
            for n in 0..(fs as usize / 50) {
                s.render_frame();
                if n_e.is_none() && s.voices[i].gain_state < (-1.0f32).exp() {
                    n_e = Some(n);
                }
            }
            let t_ms = n_e.expect("gain must fall below 1/e") as f32 / fs * 1000.0;
            // 1.08 ms time constant plus up to one control tick of latency
            // (42 us measured, 1 ms legacy)
            assert!((0.9..1.3).contains(&t_ms), "fs {fs}: 1/e after {t_ms} ms");
        }
    }

    #[test]
    fn target_waits_for_the_legacy_1_khz_tick() {
        let mut s = SynthLayer::new(48_000.0);
        s.gain_dezipper = true;
        s.measured_tick = false;
        s.note_on(60, 100);
        s.set_voice_gain(60, 0.25);
        let i = s.voices.iter().position(|v| v.active).unwrap();
        assert_eq!(s.voices[i].gain_target, 1.0);
        for _ in 0..48 {
            s.render_frame();
        }
        assert_eq!(s.voices[i].gain_target, 0.25);
    }

    #[test]
    fn target_latches_within_two_samples_on_the_measured_24_khz_tick() {
        assert_eq!(CONTROL_TICK_HZ, 24_000.0);
        for (fs, period) in [(48_000.0f32, 2usize), (96_000.0, 4)] {
            let mut s = SynthLayer::new(fs);
            assert!(s.measured_tick);
            s.gain_dezipper = true;
            s.note_on(60, 100);
            s.set_voice_gain(60, 0.25);
            let i = s.voices.iter().position(|v| v.active).unwrap();
            assert_eq!(s.voices[i].gain_target, 1.0);
            for _ in 0..period {
                s.render_frame();
            }
            assert_eq!(s.voices[i].gain_target, 0.25, "fs {fs}");
        }
    }

    #[test]
    fn legacy_tick_needs_the_full_millisecond() {
        let mut s = SynthLayer::new(48_000.0);
        s.gain_dezipper = true;
        s.measured_tick = false;
        s.note_on(60, 100);
        s.set_voice_gain(60, 0.25);
        let i = s.voices.iter().position(|v| v.active).unwrap();
        for _ in 0..47 {
            s.render_frame();
        }
        assert_eq!(s.voices[i].gain_target, 1.0);
        s.render_frame();
        assert_eq!(s.voices[i].gain_target, 0.25);
    }

    #[test]
    fn dezipper_off_is_the_legacy_path() {
        let mut a = SynthLayer::new(48_000.0);
        let mut b = SynthLayer::new(48_000.0);
        b.gain_dezipper = false;
        a.note_on(60, 100);
        b.note_on(60, 100);
        for _ in 0..256 {
            assert_eq!(a.render_frame(), b.render_frame());
        }
    }

    #[test]
    fn the_control_tick_is_the_rate_the_arm_gives_the_timer_set_up() {
        use crate::dsp_image::tests::{arm_literal, arm_word, code_v166};
        let Some(code) = code_v166() else { return };
        // Both callers of the set-up `0xC005019C(dev, half, hz)`: `ldr r2, =hz` and the `bl`.
        for (ldr, bl) in [(0xC006_99B4, 0xC006_99C0), (0xC006_9B48, 0xC006_9B54)] {
            assert_eq!(arm_literal(&code, ldr, 2), CONTROL_TICK_HZ as u32);
            let off = ((arm_word(&code, bl) << 8) as i32) >> 6;
            assert_eq!((bl + 8).wrapping_add_signed(off), 0xC005_019C);
        }
    }

    #[test]
    fn pole_and_frame_rate_are_the_words_of_the_images() {
        // OS v1.66; runs only with the update file.
        let Ok(path) = std::env::var("NS4_WAVE_TABLES") else {
            nord_testskip::skip("needs the OS update file (NS4_WAVE_TABLES)");
            return;
        };
        let path = std::path::Path::new(&path);
        let (code, os) = crate::dsp_image::bank0_code_and_version(path).unwrap();
        if os != Some(166) {
            nord_testskip::skip("NS4_WAVE_TABLES does not name the v1.66 update file");
            return;
        }
        // `b[10]` of the first voice pair, `DM(0x921B2)` of the SY image (image index 3). It is
        // a raw block stream (`tools/ns4_dsp_raw.py`): `{tag, count, address}`, tag 4 = DM words.
        let sy = crate::dsp_image::image_of(&code, 3).unwrap();
        let word = |at: usize| u32::from_le_bytes(sy[at..at + 4].try_into().unwrap());
        let (mut at, mut pole) = (0x600, None);
        while at + 12 <= sy.len() && matches!(word(at), 1 | 3 | 4) {
            let (tag, count, address) = (word(at), word(at + 4) as usize, word(at + 8) as usize);
            if tag == 4 && (address..address + count).contains(&0x9_21B2) {
                pole = Some(word(at + 12 + 4 * (0x9_21B2 - address)));
            }
            let unit = [0, 2, 4][usize::from(tag > 1) + usize::from(tag > 3)];
            at = (at + 12 + count * unit + 3) & !3;
        }
        assert_eq!(pole, Some(SY_GAIN_POLE.to_bits()));
        // the ARM's sample-rate literal
        let at = 0x1B_F74C;
        let rate = u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
        assert_eq!(rate, SY_FRAME_RATE_HZ.to_bits());
    }
}
