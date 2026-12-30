//! A panel, host or MIDI edit of a knob that a loaded program may also drive.
//!
//! [`LayerFxChain::apply_morph`] rewrites a Morph assigned field from the program's base on every
//! frame, and the delay line reads the program's 14 bit `kDlyRateClkDiv` value ahead of
//! `delay_time_ms` / `delay_sync_beats`. An edit that writes the field alone is therefore not heard
//! after a program load, so these setters move the source the audio path reads as well.

use super::fw_delay_time::{delay_index, MAX_RATE};
use super::*;

/// 14 bit `kDlyRateClkDiv` value whose free running time is nearest to `ms`.
///
/// The inverse of [`delay_index`], which falls as the value rises (VERIFIED law, see there).
/// Check: `the_rate_of_a_time_is_the_inverse_of_the_delay_law`.
fn delay_rate_of_ms(ms: f32) -> u16 {
    let ms = f64::from(ms);
    let (mut lo, mut hi) = (0u16, MAX_RATE);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if delay_index(mid) > ms {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    if lo > 0 && delay_index(lo - 1) - ms < ms - delay_index(lo) {
        lo - 1
    } else {
        lo
    }
}

impl LayerFxChain {
    /// Drive knob, `0..=1`.
    pub fn turn_drive(&mut self, v: f32) {
        self.drive_amount = v;
        self.morph.amp_drive.base = v;
    }

    /// Mid Freq / filter cutoff knob in Hz.
    pub fn turn_eq_mid_freq(&mut self, hz: f32) {
        self.eq_mid_freq_hz = hz;
        self.morph.eq_mid_freq.base = fw_eq::freq_index_of_hz(hz) / 127.0;
    }

    /// Mod 1 Rate knob in Hz (of the current `mod1_type`).
    pub fn turn_mod1_rate(&mut self, hz: f32) {
        self.mod1_rate_hz = hz;
        self.morph.mod1_rate.base = mod1_rate_norm_of_hz(self.mod1_type, hz);
    }

    /// Mod 1 Amount knob, `0..=1`.
    pub fn turn_mod1_amount(&mut self, v: f32) {
        self.mod1_amount = v;
        self.morph.mod1_amount.base = v;
    }

    /// Mod 2 Rate knob in Hz; the inverse of the law of [`Self::apply_morph`].
    pub fn turn_mod2_rate(&mut self, hz: f32) {
        self.mod2_rate_hz = hz;
        self.morph.mod2_rate.base = ((hz - 0.1) / 9.9).clamp(0.0, 1.0);
    }

    /// Mod 2 Amount knob, `0..=1`.
    pub fn turn_mod2_amount(&mut self, v: f32) {
        self.mod2_amount = v;
        self.morph.mod2_amount.base = v;
    }

    /// Delay Mix knob, `0..=1`.
    pub fn turn_delay_mix(&mut self, v: f32) {
        self.delay_mix = v;
        self.morph.delay_mix.base = v;
    }

    /// Delay Feedback knob, `0..=0.95`.
    pub fn turn_delay_feedback(&mut self, v: f32) {
        // a repeat of the loaded value keeps the full turn (`delay_feedback_knob` 1.0)
        if v != self.delay_feedback {
            self.delay_feedback = v;
            self.delay_feedback_knob = v;
            self.morph.delay_feedback.base = v;
        }
    }

    /// Reverb Mix knob, `0..=1`.
    pub fn turn_reverb_mix(&mut self, v: f32) {
        self.reverb_mix = v;
        self.morph.reverb_amount.base = v;
    }

    /// Delay Tempo knob in ms. A repeat of the current value changes nothing, so a unit switched
    /// off and on keeps the program's own time.
    pub fn turn_delay_time(&mut self, ms: f32) {
        if ms != self.delay_time_ms {
            self.delay_time_ms = ms;
            self.delay_time_pending = true;
        }
        self.settle_delay_time();
    }

    /// Writes an edited Tempo into the stored word once the delay runs free. While it is synced the
    /// word selects the division, so the edit waits (TAP sends the time before MST CLK off).
    fn settle_delay_time(&mut self) {
        if !self.delay_time_pending || self.delay_clock_sync {
            return;
        }
        self.delay_time_pending = false;
        if self.delay_rate_raw.is_some() {
            let raw = delay_rate_of_ms(self.delay_time_ms);
            self.delay_rate_raw = Some(raw);
            self.morph.delay_rate.base = f32::from(raw) / f32::from(MAX_RATE);
        }
    }

    /// Delay MST CLK: `Some(beats)` locks to the Master Clock. A new division replaces the one of
    /// the program's stored value.
    pub fn turn_delay_sync(&mut self, beats: Option<f32>) {
        if beats.is_some() && beats != self.delay_sync_beats {
            self.delay_rate_raw = None;
        }
        self.delay_clock_sync = beats.is_some();
        self.delay_sync_beats = beats;
        self.settle_delay_time();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::morph::MorphControllers;

    /// A chain with a wheel depth on every knob, as a program load leaves it (wheel at rest).
    fn morphed() -> LayerFxChain {
        let mut fx = LayerFxChain::new(48_000.0);
        fx.mod1_type = Mod1Type::Tremolo;
        for p in [
            &mut fx.morph.amp_drive,
            &mut fx.morph.eq_mid_freq,
            &mut fx.morph.mod1_rate,
            &mut fx.morph.mod1_amount,
            &mut fx.morph.mod2_rate,
            &mut fx.morph.mod2_amount,
            &mut fx.morph.delay_mix,
            &mut fx.morph.delay_feedback,
            &mut fx.morph.delay_rate,
            &mut fx.morph.reverb_amount,
        ] {
            *p = MorphParameter::new(0.2);
            p.delta_wheel = 0.1;
        }
        fx.delay_rate_raw = Some(8_000);
        fx
    }

    #[test]
    fn an_edited_knob_survives_the_morph() {
        let mut fx = morphed();
        fx.turn_drive(0.8);
        fx.turn_eq_mid_freq(2000.0);
        fx.turn_mod1_rate(6.0);
        fx.turn_mod1_amount(0.9);
        fx.turn_mod2_rate(5.05);
        fx.turn_mod2_amount(0.7);
        fx.turn_delay_mix(0.6);
        fx.turn_delay_feedback(0.5);
        fx.turn_reverb_mix(0.4);
        fx.turn_delay_time(600.0);
        fx.apply_morph(&MorphControllers::default());
        assert_eq!(fx.drive_amount, 0.8);
        assert!((fx.eq_mid_freq_hz / 2000.0 - 1.0).abs() < 0.05);
        assert!((fx.mod1_rate_hz / 6.0 - 1.0).abs() < 0.05);
        assert_eq!(fx.mod1_amount, 0.9);
        assert!((fx.mod2_rate_hz - 5.05).abs() < 0.01);
        assert_eq!(fx.mod2_amount, 0.7);
        assert_eq!(fx.delay_mix, 0.6);
        assert_eq!(fx.delay_feedback, 0.5);
        assert_eq!(fx.reverb_mix, 0.4);
        let ms = delay_index(fx.delay_rate_raw.unwrap());
        assert!((ms - 600.0).abs() < 1.0, "{ms}");
    }

    #[test]
    fn the_rate_of_a_time_is_the_inverse_of_the_delay_law() {
        for ms in [20.0f32, 50.0, 250.0, 600.0, 1416.0] {
            let got = delay_index(delay_rate_of_ms(ms));
            assert!((got - f64::from(ms)).abs() < 1.0, "{ms}: {got}");
        }
        assert_eq!(delay_rate_of_ms(5000.0), 0);
        assert!((delay_index(delay_rate_of_ms(1.0)) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_repeat_keeps_the_stored_delay_words() {
        let mut fx = morphed();
        fx.delay_sync_beats = Some(1.0);
        fx.delay_clock_sync = true;
        fx.turn_delay_time(fx.delay_time_ms);
        fx.turn_delay_sync(Some(1.0));
        assert_eq!(fx.delay_rate_raw, Some(8_000));
        fx.turn_delay_sync(None);
        assert_eq!(fx.delay_rate_raw, Some(8_000), "unsync keeps the time");
        fx.turn_delay_sync(Some(0.5));
        assert_eq!(fx.delay_rate_raw, None, "the new division is read");
        assert_eq!(fx.delay_sync_beats, Some(0.5));
    }
}
