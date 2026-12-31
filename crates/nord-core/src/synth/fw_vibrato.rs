//! The firmware's synth vibrato depth, delay and rate laws (`SynthLayer::fw_vibrato_law`, default since
//! D1467, `--legacy-synth-vibrato-law`, `docs/research/synth-vibrato-law.md`).
//!
//! The ARM sends one depth parameter `0..=127` (strip parameter `0x35`) and, in `DLY`, the delay
//! setting `D` in `1..=30`. The DSP's free-running sine swings `parameter / 128` semitones, and in
//! `DLY` each new note fades it in linearly after `0.1 D` seconds.

use super::VibratoMode;
use crate::synth::gain_dezip::SY_FRAME_RATE_HZ;

/// VERIFIED (LLE pitch of the PNO core 2 synth tap, four amounts and zero, error below 0.03
/// cent): one step of the depth parameter is `1/128` semitone.
/// Checked against the recorded peaks by `vibrato_depth_matches_the_emulated_pitch_peaks`.
const CENTS_PER_STEP: f32 = 100.0 / 128.0;
/// VERIFIED (ARM listing and harness): the parameter is `floor(source * amount_raw / 50)`, the
/// source `0..=127`, `amount_raw` the stored `0..=50`.
/// Checked by `tests::depth_follows_the_arm_parameter`.
const FULL_SOURCE: f32 = 127.0;
/// Panel cents the engine stores for `amount_raw = 50` (`synth_params::VIBRATO_MAX_CENTS`); this
/// only recovers the amount from the stored depth.
const ENGINE_FULL_CENTS: f32 = 92.0;
/// VERIFIED: a fit of the ARM's 30 fade-in step words (`tools/arm_vibrato.py law`, max error
/// 0.1 ms); the LLE measured the same fade times at five settings. Cubic in `D`, seconds.
const FADE: [f32; 4] = [0.149_994, 0.023_531_3, 0.000_788_671, -0.000_026_507_8];

/// VERIFIED (ARM harness words of `kVibRate`, `tools/arm_edit_knobs.py`): the rate
/// word of the stored knob `0..=127` is `256 (1546 + 76 n + (n + 4) / 23)` with
/// `n = round(60 knob / 127)`; all 128 words are pinned by `rate_words_match_the_arm`.
fn rate_word(knob: u32) -> u32 {
    let n = (knob.min(127) * 120 + 127) / 254;
    256 * (1546 + 76 * n + (n + 4) / 23)
}

/// The vibrato rate in Hz for the engine rate `stored_hz` (`2 + 6 knob / 127`, the decoder's
/// reading of the stored knob): PNO core 1 adds the rate word to a 32 bit phase once per pass of
/// two SY frames. VERIFIED (listing and LLE: the phase after 12,659 passes equals
/// `word * passes mod 2^32` for both rate words of `Smooth Lead`, `synth-vibrato-law.md` s5).
/// The rate words are checked by `tests::rate_words_match_the_arm`.
pub(super) fn rate_hz(stored_hz: f32) -> f32 {
    let knob = crate::exact_round::round((stored_hz - 2.0) / 6.0 * 127.0).clamp(0.0, 127.0) as u32;
    let pass_hz = f64::from(SY_FRAME_RATE_HZ) / 2.0;
    (f64::from(rate_word(knob)) * pass_hz / 4_294_967_296.0) as f32
}

/// Peak depth in cents. `engine_cents` is `SynthLayer::vibrato_depth_cents` (the Amount knob),
/// `ctrl` the controller `0..=1` of `WHL`, `A.T.` and `PED`.
///
/// `WHL` ignores the Amount knob: the parameter is the wheel value itself (VERIFIED, ARM harness).
/// `A.T.` at the default aftertouch setting scales the pressure by the amount (VERIFIED). ASSUMED:
/// `PED` scales the engine's pedal value the same way (the ARM path reads an on / off flag whose
/// writer was not found).
/// Checked by `tests::depth_follows_the_arm_parameter` and `tests::controllers_follow_the_harness`.
pub(super) fn depth_cents(mode: VibratoMode, engine_cents: f32, ctrl: f32) -> f32 {
    let amount = (engine_cents / ENGINE_FULL_CENTS).clamp(0.0, 1.0);
    let controller = crate::exact_round::round(ctrl.clamp(0.0, 1.0) * FULL_SOURCE);
    let parameter = match mode {
        VibratoMode::Off => 0.0,
        VibratoMode::On | VibratoMode::Delay => {
            crate::exact_round::floor(FULL_SOURCE * amount + 1e-3)
        }
        VibratoMode::Wheel => controller,
        VibratoMode::Aftertouch | VibratoMode::Pedal => {
            crate::exact_round::floor(controller * amount + 1e-3)
        }
    };
    parameter * CENTS_PER_STEP
}

/// Fade-in gain `0..=1` of a note `age_sec` old in `DLY` with the delay `delay_sec`
/// (`0.1 ..= 3.0`; VERIFIED: equal to `0.1 D` for stored delay `D = 1..=30` against the ARM
/// start/step tables at `0xC027A928` and `0xC027A9A4` in v1.66 `bank0_CODE.bin`, max relative
/// error start `2.71e-5`, step `1.10e-4`; checked by `tools/arm_vibrato.py` and
/// `tools/verify_lle_synth_wave15.py`, `synth-vibrato-law.md` s2).
pub(super) fn delay_gain(age_sec: f32, delay_sec: f32) -> f32 {
    ((age_sec - delay_sec) / fade_seconds(delay_sec)).clamp(0.0, 1.0)
}

/// Seconds from silence to full depth for the delay `delay_sec`.
fn fade_seconds(delay_sec: f32) -> f32 {
    let d = (delay_sec * 10.0).round().clamp(1.0, 30.0);
    FADE[0] + d * (FADE[1] + d * (FADE[2] + d * FADE[3]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SynthLayer;

    /// The engine's stored depth for a stored amount `0..=50`.
    fn stored(amount_raw: u8) -> f32 {
        f32::from(amount_raw) / 50.0 * ENGINE_FULL_CENTS
    }

    #[test]
    fn depth_follows_the_arm_parameter() {
        // LLE peaks: 9.39, 19.55, 49.23 and 99.24 cents.
        for (raw, parameter) in [(0, 0.0), (5, 12.0), (10, 25.0), (25, 63.0), (50, 127.0)] {
            let got = depth_cents(VibratoMode::On, stored(raw), 0.0);
            assert_eq!(got, parameter * CENTS_PER_STEP, "amount {raw}");
            assert_eq!(got, depth_cents(VibratoMode::Delay, stored(raw), 0.0));
        }
        assert_eq!(depth_cents(VibratoMode::Off, stored(50), 1.0), 0.0);
    }

    #[test]
    fn depth_matches_the_recorded_lle_peaks() {
        // Peaks of the PNO core 2 synth tap for amounts 5, 10, 25 and 50
        // (`docs/research/synth-vibrato-law.md` s1).
        for (raw, cents) in [(5, 9.38), (10, 19.54), (25, 49.22), (50, 99.20)] {
            let got = depth_cents(VibratoMode::On, stored(raw), 0.0);
            assert!((got - cents).abs() < 0.03, "amount {raw}: {got} vs {cents}");
        }
    }

    #[test]
    fn controllers_follow_the_harness() {
        let at = |v: u8| f32::from(v) / 127.0;
        for v in [0, 1, 32, 64, 127] {
            assert_eq!(
                depth_cents(VibratoMode::Wheel, stored(25), at(v)),
                f32::from(v) * CENTS_PER_STEP,
                "the wheel ignores the amount"
            );
        }
        for (v, parameter) in [(1, 0.0), (32, 16.0), (64, 32.0), (127, 63.0)] {
            let got = depth_cents(VibratoMode::Aftertouch, stored(25), at(v));
            assert_eq!(got, parameter * CENTS_PER_STEP, "pressure {v}");
        }
    }

    #[test]
    fn the_fade_matches_the_measured_times() {
        // LLE: D = 1, 8, 16 and 30 fade over 0.174, 0.375, 0.620 and 0.850 s.
        for (d, seconds) in [(1.0, 0.174), (8.0, 0.375), (16.0, 0.620), (30.0, 0.850)] {
            assert!((fade_seconds(d * 0.1) - seconds).abs() < 1e-3, "D {d}");
        }
        assert_eq!(delay_gain(0.79, 0.8), 0.0);
        assert!((delay_gain(0.8 + 0.1876, 0.8) - 0.5).abs() < 1e-3);
        assert_eq!(delay_gain(1.2, 0.8), 1.0);
    }

    #[test]
    fn a_legato_note_change_restarts_the_fade_only_under_the_law() {
        let age_after_overlap = |law: bool| {
            let mut synth = SynthLayer::new(48_000.0);
            synth.mono = true;
            synth.legato = true;
            synth.fw_vibrato_law = law;
            synth.note_on(60, 100);
            for _ in 0..4_800 {
                synth.render_frame();
            }
            synth.note_on(67, 100);
            synth.voices.iter().find(|v| v.gate).map(|v| v.age_sec)
        };
        assert_eq!(age_after_overlap(true), Some(0.0));
        assert!(age_after_overlap(false).is_some_and(|age| age > 0.09));
    }

    #[test]
    fn rate_words_match_the_arm() {
        use super::super::tests_capture_digest::digest;
        assert_eq!(digest((0..128).map(rate_word)), 0x606F_5581_B140_AEC0);
    }

    #[test]
    fn rate_runs_from_the_knob_ends_of_the_firmware() {
        assert!((rate_hz(2.0) - 1.9997).abs() < 1e-3);
        assert!((rate_hz(8.0) - 7.9006).abs() < 1e-3);
    }

    #[test]
    fn the_rate_law_moves_the_phase_only_when_on() {
        let phase = |law: bool| {
            let mut synth = SynthLayer::new(48_000.0);
            synth.vibrato_rate_hz = 8.0;
            synth.fw_vibrato_law = law;
            synth.note_on(60, 100);
            for _ in 0..4_800 {
                synth.render_frame();
            }
            synth.vib_phase / std::f32::consts::TAU
        };
        // 0.1 s: 0.8 turns at 8 Hz, 0.79 turns at 7.9006 Hz.
        assert!((phase(false) - 0.8).abs() < 2e-3);
        assert!((phase(true) - 0.790).abs() < 2e-3);
    }

    #[test]
    fn the_law_is_on_by_default_and_off_on_the_legacy_layer() {
        assert!(SynthLayer::new(48_000.0).fw_vibrato_law);
        assert!(!SynthLayer::legacy(48_000.0).fw_vibrato_law);
    }
}
