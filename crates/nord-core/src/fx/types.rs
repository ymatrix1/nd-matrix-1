//! FX enums, `MasterClock` and the per-chain morph set.

use super::*;
use crate::midi_clock::{CLOCK_BPM_MAX, CLOCK_BPM_MIN};
use crate::phase_wrap::wrap_pos;

/// Modulation Slot 1 modes (`Mod 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod1Type {
    Off,
    Tremolo,
    AutoPan,
    RingMod,
    Wah,
    /// Envelope-follower auto-wah (manual p.49). Appended: host indices of earlier variants are stable.
    AutoWah,
    /// Ducking LFO (manual p.50), see `mod1_dynamic.rs`.
    Pump,
}

/// Modulation Slot 2 modes (`Mod 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mod2Type {
    Off,
    Chorus,
    Flanger,
    Phaser,
    Vibe,
    /// Rotating-speaker style effect (manual p.51), see `mod2_spin.rs`. Appended: earlier indices stable.
    Spin,
    /// Eminent-style three-line ensemble (manual p.50), see `mod2_spin.rs`.
    Ensemble,
}

/// Amp simulation modes (`Amp Sim / EQ`).
///
/// VERIFIED (the firmware strings only, `tools/verify_fx_mod_lim_types.py`): OS v1.66
/// `bank0_CODE.bin` holds, from `0x2cc6cc`: `Twin Type I`, `Twin Type II`, `JC Type I`,
/// `JC Type II`, `Small Speaker`, `Very Small Speaker`, `To Rotary`, `LP24`, `HP24`. This enum
/// does not have those names or that order, and no check ties it to the strings.
/// EMPIRICAL (numeric index 0..9 = off, Twin, Twin II, JC, JC II, Small, Small II, To Rotary, LP, HP):
/// third-party `ns4decode` (MIT, Randy 2024) `ns4names.AmpEQmode`, cross-checked on factory programs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmpCabinet {
    #[default]
    Off,
    Small,
    Jc,
    Twin,
    ToRotary,
    LpFilter,
    HpFilter,
}

/// Feedback loop filter voicings for `Delay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DelayFilterMode {
    #[default]
    Off,
    Hp,
    Lp,
    Bp,
}

/// Delay feedback effect (`Delay Feedback Effect`): `Off` = Bypass.
///
/// VERIFIED (the firmware strings only, `tools/verify_fx_mod_lim_types.py`): OS v1.66
/// `bank0_CODE.bin` holds `Ensemble Deep`, `Vibe`, `Flam 20 ms`, `Flam 40 ms`, `Space 50 Wet`,
/// `Space 100 Wet` from `0x2cc790`, then the label `Delay Feedback Effect` at `0x2cc7e0`. This
/// enum does not have those names (one variant each for Flam and Space, plus `Chorus`), and no
/// check ties it to the strings.
/// EMPIRICAL (behaviour, vendor manual v1.6X pp. 50-51, not checked against firmware here):
/// ENS/VIBE/CHOR are the Mod 2 counterparts; FLAM = ping-pong with offset L/R channels (variation: 40 ms instead of
/// 20 ms); SPACE = reverb-like diffusion, 50 % mixed (variation: 100 % wet). The firmware stages are
/// ported separately (`fw_delay_ens`, `fw_delay_vibe`, `fw_delay_chorus`, `fw_delay_flam`,
/// `fw_delay_space`, all on by default since D1592 and D1993); the numbers of the engine's own approximation are ASSUMED.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DelayFeedbackFx {
    #[default]
    Off,
    Ensemble,
    Vibe,
    Chorus,
    Flam,
    Space,
}

/// Length of the short modulation / offset buffers of the delay feedback effect (samples).
pub(super) const DFX_BUF_LEN: usize = 4096;
/// Schroeder all-pass lengths for `Space` (`[L0, L1, R0, R1]`, primes).
pub(super) const DFX_AP_LENGTHS: [usize; 4] = [151, 233, 173, 257];

/// Tempo-synced rhythmic subdivisions for `Delay` when `delay_clock_sync` is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DelaySubdivision {
    Quarter,
    #[default]
    DottedEighth,
    Eighth,
    Sixteenth,
}

impl DelaySubdivision {
    /// Returns beat multiplier relative to a quarter note (`1.0`).
    #[inline]
    pub fn beats(self) -> f32 {
        match self {
            Self::Quarter => 1.0,
            Self::DottedEighth => 0.75,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
        }
    }
}

/// Reverb room size models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReverbModel {
    Off,
    Booth,
    Room,
    Stage,
    Spring,
    Hall,
    Cathedral,
}

/// Reverb tonal voicing & Chorale modulation modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReverbColor {
    #[default]
    Normal,
    Bright,
    Dark,
    Chorale,
}

/// The tempo the clock and the synced delay run at: 30..=300 BPM, or the range of the firmware
/// clock estimator when `wide`.
pub(crate) fn clamp_tempo(bpm: f32, wide: bool) -> f32 {
    if wide {
        bpm.clamp(CLOCK_BPM_MIN, CLOCK_BPM_MAX)
    } else {
        bpm.clamp(30.0, 300.0)
    }
}

/// Global Master Clock (`BPM` and normalized beat phase).
#[derive(Debug, Clone, Copy)]
pub struct MasterClock {
    pub bpm: f32,
    pub beat_phase: f32,
    /// Set by `Stage4Engine::set_clock_tempo` once a tempo outside 30..=300 arrives from the
    /// firmware clock estimator; the range is then [`CLOCK_BPM_MIN`]..=[`CLOCK_BPM_MAX`].
    pub wide_range: bool,
}

impl Default for MasterClock {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            beat_phase: 0.0,
            wide_range: false,
        }
    }
}

impl MasterClock {
    pub fn advance(&mut self, sample_rate: f32) {
        let beats_per_sec = clamp_tempo(self.bpm, self.wide_range) / 60.0;
        self.beat_phase = wrap_pos(self.beat_phase + beats_per_sec / sample_rate, 1.0);
    }
}

/// Per-parameter Morph (`Wheel` / `A.T.` / `CtrlPed`) bases and deltas for a layer FX chain.
///
/// A parameter is driven only when at least one delta is non-zero; otherwise the plain field is left alone.
#[derive(Debug, Clone, Copy)]
pub struct FxMorphSet {
    pub mod1_rate: MorphParameter,
    pub mod1_amount: MorphParameter,
    pub mod2_rate: MorphParameter,
    pub mod2_amount: MorphParameter,
    pub eq_mid_freq: MorphParameter,
    pub amp_drive: MorphParameter,
    pub delay_mix: MorphParameter,
    pub delay_feedback: MorphParameter,
    pub reverb_amount: MorphParameter,
    /// `Edt_Effects_kDlyRateClkDiv` (14 bit, base `delay_rate_raw / 16383`). Only the opt-in
    /// firmware delay time (`FirmwareFx::delay_time`) reads the morphed value (D204).
    pub delay_rate: MorphParameter,
}

impl Default for FxMorphSet {
    fn default() -> Self {
        let p = MorphParameter::new(0.0);
        Self {
            mod1_rate: p,
            mod1_amount: p,
            mod2_rate: p,
            mod2_amount: p,
            eq_mid_freq: p,
            amp_drive: p,
            delay_mix: p,
            delay_feedback: p,
            reverb_amount: p,
            delay_rate: p,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn master_clock_advances_beat_phase_and_wraps() {
        let mut c = MasterClock::default();
        for _ in 0..200_000 {
            c.advance(48_000.0);
            assert!((0.0..1.0).contains(&c.beat_phase));
        }
    }
}
