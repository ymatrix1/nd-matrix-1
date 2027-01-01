//! Per-voice state of the polyphonic synth layer.

use super::*;

/// Individual polyphonic synth voice.
#[derive(Debug, Clone, Copy)]
pub struct SynthVoice {
    /// A sample voice whose bank was replaced: it reads `SynthLayer::retired_sample` and stays a
    /// sample voice whatever the layer now plays.
    pub(super) retired: bool,
    /// The voice started on a sample layer, so it plays the multisample.
    pub(super) reads_bank: bool,
    /// Age of this voice's note-on (`voice_pool.rs`).
    pub(super) born: voice_pool::NoteAge,
    /// The key is up and only a pedal keeps the gate open (`voice_pool.rs`).
    pub(super) key_up: bool,
    pub active: bool,
    pub gate: bool,
    pub note: u8,
    /// Sounding octave latched at note on; `fw_cutoff` key tracking reads it.
    pub octave: i8,
    pub velocity: f32,
    /// Pattern pan `-1..=1` (`0` = unpanned, bit-identical mix).
    pub pan: f32,
    pub gain: f32,
    /// Gain target latched at the control tick (`gain_dezip.rs`).
    pub gain_target: f32,
    /// Smoothed gain applied when the de-zipper is on.
    pub gain_state: f32,
    pub freq_hz: f32,
    pub phase: f32,
    pub mod_phase: f32,
    pub op3_phase: f32,
    pub mod_feedback_state: f32,
    pub(super) fm_uni: super::fm_unison::FmUnisonState,
    pub mod_env: f32,
    /// Target pitch for glide; `freq_hz` slews toward it.
    pub target_freq_hz: f32,
    /// Latched glide speed in semitones per second (`SynthLayer::glide_law`); 0 uses `glide_sec`.
    pub(super) glide_rate: f32,
    /// Dedicated filter envelope level (`0..1`).
    pub fenv: f32,
    pub fenv_attack_done: bool,
    /// Oscillator envelope level (`0..1`).
    pub oenv: f32,
    pub oenv_attack_done: bool,
    /// Seconds since note-on (vibrato delay).
    pub age_sec: f32,
    /// Unison detuned oscillator phases (low, high).
    pub uni_phase: [f32; 4],
    /// Increments and time of the stage lanes, kept across notes (`lane_phases.rs`).
    pub(super) lane_run: super::lane_phases::LaneRun,
    pub uni_supersaw: [[f32; SUPERSAW_VOICES]; 4],
    pub supersaw_phases: [f32; SUPERSAW_VOICES],
    /// Firmware stage oscillator state (`fw_stages.rs`, strip chain with `strip_stages`).
    pub stage: FwStageState,
    pub amp_env: f32,
    pub filter: ZdfFilter,
    pub filter_right: ZdfFilter,
    /// Firmware filter states (`FilterEngine::Firmware`), left and right.
    pub fw_filter: FwFilter,
    pub fw_filter_right: FwFilter,
    /// Memo of the filter prologue (`fw_coef_memo.rs`).
    pub fw_memo: fw_coef_memo::FwCoefMemo,
    /// Firmware strip chain state (`SynthChain::FirmwareStrip`).
    pub strip: StripVoice,
    pub sample_zone_idx: Option<usize>,
    pub sample_pos: f64,
    /// Read positions of the unison partner voices in Sample mode (the unison levels use 2..4).
    pub uni_sample_pos: [f64; 4],
    /// Loop state of each read head (`sample_loop.rs`); the first is also the dry head's.
    pub(super) loop_heads: [super::sample_loop::LoopHead; 4],
    /// Fast Atk fade-in of the note (`sample_fade_in.rs`).
    pub sample_fade_in: super::sample_fade_in::FadeIn,
    /// Second release gain of a String sample (`string_release.rs`).
    pub(super) string_release: super::string_release::VoiceStringRelease,
    pub sample_step: f64,
    /// Pitch following of a `SAMPLES` voice (`sample_follow.rs`).
    pub(super) sample_follow: super::sample_follow::SampleFollow,
    /// Zones and pan of a `SAMPLES` voice under Unison (`sample_unison.rs`).
    pub(super) sample_unison: Option<super::sample_unison::UnisonPlan>,
    pub sample_lp_state: f32,
    pub sample_lp_state_right: f32,
    /// The sample's peaking band (`sample_eq`), set at note-on.
    pub(super) sample_eq: Option<super::sample_eq::VoiceEq>,
    /// Level of the note's sample (`sample_level.rs`), 1.0 without map gains.
    pub(super) sample_level: f32,
    /// The level above replaces the stroke gain baked into the zones' PCM.
    pub(super) sample_map_law: bool,
    /// The sample's velocity low-pass (`sample_vel`), set at note-on.
    pub(super) sample_vel: Option<super::sample_vel::VoiceVelFilter>,
    /// `Fm` oscillator, opt-in `fw_fm_voice`: the firmware voice and its resampler
    /// (`fw_fm::FmVoiceStream`). `None` outside that path, or when the layer's `(bank, category,
    /// wave)` do not name a captured FM type.
    pub fw_fm: Option<FmVoiceStream>,
}

impl Default for SynthVoice {
    fn default() -> Self {
        Self {
            retired: false,
            reads_bank: false,
            born: (0, 0),
            key_up: false,
            active: false,
            gate: false,
            note: 0,
            octave: 0,
            velocity: 0.8,
            pan: 0.0,
            gain: 1.0,
            gain_target: 1.0,
            gain_state: 0.0,
            freq_hz: 440.0,
            phase: 0.0,
            mod_phase: 0.0,
            op3_phase: 0.0,
            mod_feedback_state: 0.0,
            fm_uni: Default::default(),
            mod_env: 0.0,
            target_freq_hz: 440.0,
            glide_rate: 0.0,
            fenv: 0.0,
            fenv_attack_done: false,
            oenv: 0.0,
            oenv_attack_done: false,
            age_sec: 0.0,
            uni_phase: UNISON_START_PHASES,
            lane_run: Default::default(),
            uni_supersaw: [SUPERSAW_PHASE_INITS; 4],
            supersaw_phases: SUPERSAW_PHASE_INITS,
            stage: FwStageState::default(),
            amp_env: 0.0,
            filter: ZdfFilter::default(),
            filter_right: ZdfFilter::default(),
            fw_filter: FwFilter::default(),
            fw_filter_right: FwFilter::default(),
            fw_memo: fw_coef_memo::FwCoefMemo::default(),
            strip: StripVoice::default(),
            sample_zone_idx: None,
            sample_pos: 0.0,
            uni_sample_pos: [0.0; 4],
            loop_heads: Default::default(),
            sample_fade_in: Default::default(),
            string_release: Default::default(),
            sample_step: 1.0,
            sample_follow: Default::default(),
            sample_unison: None,
            sample_lp_state: 0.0,
            sample_lp_state_right: 0.0,
            sample_eq: None,
            sample_level: 1.0,
            sample_map_law: false,
            sample_vel: None,
            fw_fm: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_voice_is_idle_with_unit_sample_step() {
        let v = SynthVoice::default();
        assert!(!v.active);
        assert_eq!(v.sample_step, 1.0);
    }
}
