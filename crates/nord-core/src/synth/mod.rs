//! 3-Layer Nord Wave 2 Derived Synth Engine (`DSPS` — PolyBLEP VA + ZDF Ladder Filter + LFO + Arp).
//!
//! Spec: `docs/specs/synth-engine.md`

use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub use crate::synth_sample::{LoadedSynthSample, SampleTimbre, SynthSampleSound};
use crate::synth_tables::{
    lfo_pitch_semitones, unison_voice_gain, UNISON_VOICES, UNISON_VOICE_COUNT,
    UNISON_WEAK_CHANNEL_GAIN,
};
pub use crate::synth_types::{
    ArpMode, FilterModel, LfoDestination, LfoShape, NotePriority, SynthOscMode, VaWaveform,
    VibratoMode,
};
pub use crate::synth_wavetable::NUM_WAVETABLES;
use crate::synth_wavetable::{sample_wavetable, wavetable_bank};
pub use fw_lfo::{clock_bin, clock_hz, SH_SEEDS};
pub use sample_dyn::SampleDynamics;

mod arp;
mod arp_gate;
mod arp_late_key;
mod arp_midi;
mod arp_order;
mod arp_pool;
pub mod arp_rate;
mod arp_step_law;
mod cut;
mod dsp;
mod env_edit;
pub mod filter_gain;
mod fm_unison;
mod fw_adr_chain;
mod fw_adr_law;
mod fw_coef_memo;
mod fw_cutoff_env;
mod fw_env_rates;
mod fw_env_settled;
mod fw_filter;
pub mod fw_filter_law;
mod fw_filter_table_d;
mod fw_filter_tables;
mod fw_fm;
mod fw_glide;
mod fw_knob_laws;
mod fw_knob_words;
mod fw_ladder;
pub mod fw_ladder_law;
mod fw_ladder_makeup;
mod fw_ladder_os;
mod fw_ladder_tables;
mod fw_lfo;
mod fw_lfo_output;
mod fw_misc;
mod fw_osc_ctrl;
mod fw_pure;
mod fw_rare;
pub mod fw_res_smoother;
mod fw_shape;
mod fw_shape34;
mod fw_sine3;
mod fw_sine_hp;
mod fw_sine_warps;
mod fw_stage3;
mod fw_stage3_tables;
mod fw_stages;
mod fw_strip_cutoff;
mod fw_sub;
mod fw_super1;
mod fw_super2;
mod fw_sync;
mod fw_sync1;
mod fw_sync3;
mod fw_sync6;
mod fw_sync_table;
mod fw_velocity;
mod fw_vibrato;
mod fw_voice_drive;
mod fw_wave;
pub(crate) mod fw_wave_tables;
pub(crate) mod fw_wave_words;
mod gain_dezip;
mod hw_saw;
mod key_velocity;
mod lane_phases;
mod layer_pan;
mod measured;
mod mono_restart;
mod p_block;
mod p_lle;
mod p_stage_words;
mod p_start_phases;
mod p_table;
mod p_type;
mod p_unison;
mod p_wave_mode;
mod p_words;
mod pattern;
mod pattern_presets;
mod pedal_release;
mod perf;
mod press_order;
mod render;
mod render_va;
mod run_switches;
mod sample_level;
pub(crate) use sample_level::key_levels as sample_key_levels;
mod sample_dyn;
mod sample_eq;
mod sample_fade_in;
mod sample_follow;
mod sample_loop;
mod sample_osc;
pub mod sample_preset;
mod sample_slot;
mod sample_unison;
mod sample_vel;
mod sound_init;
mod string_release;
mod strip_map;
mod strip_path;
#[cfg(test)]
mod tests_capture_digest;
#[cfg(test)]
mod tests_fixed_osc_ctrl;
#[cfg(test)]
mod tests_fw_osc_ctrl;
#[cfg(test)]
mod tests_fw_rare_golden;
#[cfg(test)]
mod tests_fw_shape_switch;
#[cfg(test)]
mod tests_osc_ctrl_env_velocity;
#[cfg(test)]
mod tests_osc_env_attack;
#[cfg(test)]
mod tests_sound_change;
pub use arp_order::{extra_notes, zigzag_index, MAX_RANGE_EXTRA_THIRDS};
use dsp::unison_pan;
pub use dsp::{poly_blep, ZdfFilter, FM_RATIOS};
pub use fw_adr_chain::{fw_adr_step, FwAdrAction, FwAdrRecord, FW_ADR_LIMIT};
pub use fw_cutoff_env::{
    fw_cutoff_hz_of_knob, fw_env_cutoff_hz, fw_hz_of_r, fw_lfo_cutoff_hz, fw_lfo_semitones,
    fw_r_of_hz, fw_stage_r_of_knob, FW_R_CLIP, FW_STAGE_RATE_HZ,
};
pub use fw_env_rates::{
    attack_coeff, attack_time_passes, decay_release_coeff, rate_index_from_word, RateTables,
    DEFAULT_TABLES, LEGACY_TABLES, RATE_INDEX_MAX, SETTLED_TABLES,
};
pub use fw_filter::{
    cutoff_to_r, FilterEngine, FwCoefs, FwFilter, FwFilterType, TablePos, FW_CLIP_LIMIT,
    FW_CUTOFF_MAX_FRACTION, FW_CUTOFF_MIN_HZ,
};
pub use fw_fm::{
    fm_stage1, fm_stage2, fm_table, fm_table_for, partial_words as fm_partial_words, prepare_fm,
    voice::midi_of_freq as fm_midi_of_freq, FmInputs, FmProgram, FmState, FmTable, FmVoice,
    FmVoiceStream, TABLE_WORDS as FM_TABLE_WORDS,
};
pub use fw_knob_laws::{
    cutoff_word_for_knob, rate_index_for_knob, rate_word_for_knob, unit_word_for_knob, EnvKnobs,
    StripKnobs, DECAY_DISPLAY_TAU,
};
pub(crate) use fw_ladder_makeup::{attach as attach_ladder_makeup, load as load_ladder_makeup};
pub use fw_pure::PureWave;
pub use fw_shape::{fw_shape_wave, fw_shape_width};
pub use fw_stages::{noise_sample, noise_step, saw_diff, spread_u, FwStage, FwStageState};
pub use fw_strip_cutoff::{fw_cutoff_cycles_per_sample, fw_strip_cutoff_r, FW_CUTOFF_CLIP};
pub use fw_super2::{tables as boot_tables, Super24Tables};
pub use fw_velocity::{
    amp_gain as fw_amp_velocity_gain, filter_factor as fw_filter_velocity_factor,
};
pub use fw_wave::{
    install_wave_tables, prepare_wave_bank, wave_table, wave_tables_installed, WaveBankState,
};
pub use fw_wave_tables::{tables_from_code, tables_from_file, WAVE_TABLES};
pub use gain_dezip::{
    gain_pole_for, CONTROL_TICK_HZ, LEGACY_CONTROL_TICK_HZ, SY_FRAME_RATE_HZ, SY_GAIN_POLE,
};
pub use hw_saw::{firmware_blep_step, firmware_saw, firmware_saw_fade, SawModel};
pub use key_velocity::{
    key_velocity_g, key_velocity_g_fit, key_velocity_gain, KEY_CURVE_SATURATION, KEY_VELOCITY_G,
};
pub use layer_pan::{layer_pan_gains, layer_pan_position, layer_pan_raw, LAYER_PAN_MAX};
pub use measured::{
    supersaw_outer_cents, supersaw_voice_ratio, ENV_DECAY_TAU_FRACTION_MEASURED,
    FILTER_ENV_OCTAVES_MEASURED, OSC_ENV_PITCH_OCTAVES_MEASURED, SUPERSAW_OUTER_CENTS,
    SUPERSAW_VOICES, VIBRATO_DEPTH_SCALE_MEASURED,
};
pub use p_block::{PBlock, PSpec};
pub use p_lle::lle_level;
pub use p_stage_words::StageWords;
#[cfg(test)]
pub(crate) use p_start_phases::tests::made_up as made_up_start_phases;
pub(crate) use p_start_phases::{attach as attach_start_phases, load as load_start_phases};
pub use p_table::{PTable, PTableSpec, PWave, PWAVE_COUNT};
pub use p_type::{row_type_cutoff_scale, row_type_cutoff_scale_with, type_cutoff_scale};
pub use p_unison::{stage_unison, StageUnison, UnisonMix};
pub(crate) use p_words::type_of as type_of_wave;
pub use p_words::{type_count, type_of, words_for, words_of_type, PWords, GAIN_PER_P16};
pub use pattern::{pan_gains, CustomPattern, PatternPan, ACCENT_VELOCITY_BOOST, PATTERN_MAX_STEPS};
pub use perf::{
    ClockDivision, GatePattern, PerfState, PATTERN_PRESETS, PATTERN_PRESET_COUNT,
    PATTERN_PRESET_MAX,
};
pub(crate) use sample_eq::sample_eq_status_of;
pub use sample_eq::{sample_eq_status, SampleEqTables};
pub use sample_osc::{SampleInterpolation, SAMPLE_INTERPOLATION};
pub(crate) use sample_vel::sample_vel_status_of;
pub use sample_vel::{sample_vel_status, SampleVelTable};
pub use strip_map::{
    attack_index, attack_seconds, cutoff_hz_from_word, decay_index, decay_seconds,
    strip_word_for_cutoff, STRIP_PASS_FRAMES,
};
use strip_path::StripKey;
pub use strip_path::{StripEnvRecords, StripParams, StripVoice, SynthChain};
pub use voice::SynthVoice;
pub(crate) use voice_channels::ChannelStart;
pub(crate) use voice_pool::NoteAge;
#[cfg(test)]
mod tests_arp_walk;
#[cfg(test)]
mod tests_envelope;
#[cfg(test)]
mod tests_fw_env_ladder;
#[cfg(test)]
mod tests_fw_filter_golden;
#[cfg(test)]
mod tests_fw_image_words;
#[cfg(test)]
mod tests_fw_velocity;
#[cfg(test)]
mod tests_fw_verified_data;
#[cfg(test)]
mod tests_pass_period;
#[cfg(test)]
#[rustfmt::skip]
mod tests_fw_fm_golden;
#[cfg(test)]
mod tests_arp_pattern_steps;
#[cfg(test)]
mod tests_boxxx_default;
#[cfg(test)]
mod tests_fw_adr_law;
#[cfg(test)]
mod tests_fw_cutoff;
#[cfg(test)]
mod tests_fw_fm_level;
#[cfg(test)]
mod tests_fw_ladder_golden;
#[cfg(test)]
mod tests_fw_ladder_law;
#[cfg(test)]
mod tests_fw_ladder_strip;
#[cfg(test)]
mod tests_fw_lfo_dual_gates;
#[cfg(test)]
mod tests_fw_pure_render;
#[cfg(test)]
mod tests_fw_shape_golden;
#[cfg(test)]
mod tests_fw_stage3_golden;
#[cfg(test)]
mod tests_fw_stage_golden;
#[cfg(test)]
mod tests_fw_stage_golden10;
#[cfg(test)]
mod tests_fw_stage_golden11;
#[cfg(test)]
mod tests_fw_stage_golden12;
#[cfg(test)]
mod tests_fw_stage_golden12_pulse;
#[cfg(test)]
mod tests_fw_stage_golden12_sync;
#[cfg(test)]
mod tests_fw_stage_golden2;
#[cfg(test)]
mod tests_fw_stage_golden3;
#[cfg(test)]
mod tests_fw_stage_golden4;
#[cfg(test)]
mod tests_fw_stage_golden5;
#[cfg(test)]
mod tests_fw_stage_golden6;
#[cfg(test)]
mod tests_fw_stage_golden7;
#[cfg(test)]
mod tests_fw_stage_golden8;
#[cfg(test)]
mod tests_fw_stage_golden9;
#[cfg(test)]
mod tests_fw_stage_image_words;
#[cfg(test)]
mod tests_fw_wave_level;
#[cfg(test)]
mod tests_hw_saw_golden;
#[cfg(test)]
mod tests_image;
#[cfg(test)]
mod tests_knob_select;
#[cfg(test)]
mod tests_osc_lfo;
#[cfg(test)]
mod tests_osc_pre_filter;
#[cfg(test)]
mod tests_pattern_edit;
#[cfg(test)]
mod tests_pattern_start;
#[cfg(test)]
mod tests_pattern_tie;
#[cfg(test)]
mod tests_perf;
#[cfg(test)]
mod tests_resonance;
#[cfg(test)]
mod tests_sample_follow;
#[cfg(test)]
mod tests_sample_pitch;
#[cfg(test)]
mod tests_sample_unison;
#[cfg(test)]
mod tests_sample_unison_fw;
#[cfg(test)]
mod tests_sample_velocity;
#[cfg(test)]
mod tests_strip;
#[cfg(test)]
mod tests_super_lp24_a25;
#[cfg(test)]
mod tests_verified_data;
mod voice;
mod voice_alloc;
mod voice_channels;
mod voice_pool;
pub use voice_pool::{SAMPLE_POOL_RECORDS, SYNTH_POOL_VOICES};
pub mod voice_edges;

#[cfg(test)]
pub(crate) mod test_util {
    use super::*;

    pub(crate) fn render_n(synth: &mut SynthLayer, n: usize) -> Vec<[f32; 2]> {
        (0..n).map(|_| synth.render_frame()).collect()
    }

    pub(crate) fn energy(frames: &[[f32; 2]]) -> f32 {
        frames.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum()
    }

    pub(crate) fn samples_until_freq(s: &mut SynthLayer, target: f32) -> usize {
        for n in 0..400_000 {
            s.render_frame();
            let v = s.voices.iter().find(|v| v.active).unwrap();
            if (v.freq_hz - target).abs() < target * 0.001 {
                return n;
            }
        }
        panic!("glide never reached target");
    }
}

/// Maximum polyphonic voices per Synth layer. Pre-allocated with zero heap allocations during playback.
pub const MAX_SYNTH_VOICES: usize = 16;

/// ASSUMED: start phases of the four unison voices; they only decorrelate the voices.
pub(crate) const UNISON_START_PHASES: [f32; 4] = [0.0, 0.31, 0.57, 0.83];

/// Octaves of cutoff sweep at full Filter Env Amt.
///
/// EMPIRICAL: Audible Genius "laser zap" clip (LPM filter, Freq 468 Hz, Env Amt 7.4, env
/// 0.5 ms / 2.07 s, Pure Saw G4, resonance high): the resonance peak starts about 5-6 octaves above
/// 468 Hz, i.e. 7-8 octaves per full scale. Accuracy about +/-1 octave (peak snaps to harmonics of
/// the 392 Hz note, onset time uncertain). Replaces an inherited ASSUMED 3 octaves.
const FILTER_ENV_OCTAVES: f32 = 8.0;

/// Ratio of the audible filter and oscillator envelope decay time constant to the displayed Decay.
///
/// EMPIRICAL: filter envelope, same clip as above; the resonance peak, in octaves above the base cutoff, falls by a factor
/// 0.77 per 0.1 s (tau 0.38 s) while the display reads 2.07 s, so tau = 0.18 x display. One decay
/// value only; the shape (exponential in octaves) fits the nine tracked points within 10 %. The
/// oscillator envelope agrees: Audible Genius pitch-blip clip, displayed Decay 100 ms, pitch falls
/// x0.88..0.93 per 2 ms (tau 16-27 ms, predicted 18 ms). The amp envelope is NOT covered (its clip
/// settings had no decay); it keeps tau = displayed Decay.
const ENV_DECAY_TAU_FRACTION: f32 = 0.18;

/// Seconds the Delay-mode vibrato takes to fade from zero to full depth after its delay.
///
/// EMPIRICAL: 0.40..0.45 s measured on a real Stage 4 (Audible Genius "Delayed vibrato" clip,
/// Delay 0.7 s, f0 tracking); see `docs/research/synth-0x2f-ns4decode-crosscheck.md`.
const VIBRATO_DELAY_RAMP_SEC: f32 = 0.45;

/// Roland/Nord 7-saw detune spread coefficients relative to fundamental.
const SUPERSAW_DETUNES: [f32; 7] = [
    -0.11002313,
    -0.06288439,
    -0.01952356,
    0.0,
    0.01991221,
    0.06216538,
    0.10745242,
];

/// Initial phase offsets for the 7 SuperSaw oscillators to prevent constructive crests.
/// The 16 voices of the measured Super Saw (`measured_laws`) continue the sequence; the first
/// seven are the legacy values so the default render does not change.
const SUPERSAW_PHASE_INITS: [f32; SUPERSAW_VOICES] = [
    0.0, 0.24, 0.46, 0.68, 0.82, 0.15, 0.57, 0.33, 0.91, 0.07, 0.62, 0.39, 0.76, 0.21, 0.52, 0.88,
];

/// Single 16-Voice Polyphonic Synth Layer (`Synth A`, `Synth B`, or `Synth C`) with LFO and Arpeggiator.
#[derive(Debug, Clone)]
pub struct SynthLayer {
    pub sample_rate: f32,
    pub osc_mode: SynthOscMode,
    pub waveform: VaWaveform,
    /// Saw shape of `Saw` / `SuperSaw` (default `Classic`; `Firmware` is the `0x12501F` model).
    pub saw_model: SawModel,
    /// `--synth-osc-stage-rate`: the strip's saw and PURE stages take the increment per stage
    /// sample ([`SawModel::FirmwareStage`]). Off: per SY frame (`FirmwareSy`).
    pub fw_osc_stage_rate: bool,
    /// Smooth the voice gain like the SY DSP (default off, see `gain_dezip.rs`).
    pub gain_dezipper: bool,
    /// Gain targets latch at the measured 24 kHz ARM timer tick (default `true`, D131); `false`
    /// is the legacy 1 kHz tick (`--legacy-1khz-tick`). Only read when the de-zipper or the strip
    /// chain is on.
    pub measured_tick: bool,
    /// The decoded oscillator is in the ANALOG SHAPE category (`osc_category == 3`); only the
    /// strip chain reads it (`render.rs`).
    pub osc_shape_category: bool,
    /// Per-voice signal chain (default `Legacy`; `FirmwareStrip` is `strip_path.rs`).
    pub chain: SynthChain,
    /// Strip chain only: voice level from the key-down velocity series `g(vel) / 127` instead of the
    /// linear velocity (`key_velocity.rs`, default on; no effect on the legacy chain).
    pub strip_key_velocity: bool,
    /// Velocity from the ORG core 2 pass (`fw_velocity.rs`, `--firmware-synth-velocity`; default on since D142, off in `legacy`):
    /// the amp gain `V(setting, g)` replaces the linear `amp_velocity` blend and the filter-envelope
    /// depth follows `G / 128`, with `g` the ARM key byte of the velocity.
    pub firmware_velocity: bool,
    /// Strip chain only: the ANALOG SHAPE category plays as the firmware stage `0x1212D3` with this
    /// shape word (`fw_shape.rs`; the idle frame holds 0.5, the knob scale is open); `None` keeps
    /// the ASSUMED saw placeholder.
    pub strip_shape: Option<f32>,
    /// Opt-in `--synth-fw-shape`: Shape saw plays stage `0x12169D` (Osc Ctrl moves its second saw)
    /// instead of a plain saw.
    pub fw_shape_waves: bool,
    /// Opt-in `--synth-fw-rare-waves`: SUB OSC 1 and 2, SYNC 0 and SHAPE SINE 6 play their stages
    /// (`fw_rare.rs`) instead of the stand-in waveform; strip chain with `strip_stages` only.
    pub fw_rare_waves: bool,
    /// Strip chain only (opt-in): empirical oscillator-stage parameter block (`p_block.rs`).
    pub p_block: Option<PBlock>,
    /// Strip chain only (opt-in): the per-wave P table (`p_table.rs`); overrides `p_block` and also
    /// scales the oscillators that have no stage block of their own.
    pub p_table: Option<PTable>,
    /// Row of the table the decoded oscillator plays through (set from `(category, wave)`).
    pub p_wave: PWave,
    /// Row gain of the decoded ANALOG wave under `--synth-p lle` ([`lle_level`]); `None` keeps the
    /// gain of the table row.
    pub lle_level: Option<f32>,
    /// P words of the unison stage of the oscillator (MULTI, SUPER), used when the table is the
    /// verified-words one (`PTable::words`, `--synth-p verified`).
    pub stage_words: Option<StageWords>,
    /// Unison words of the layer's stage wave, set with `stage_words` at program load.
    pub stage_unison_words: Option<StageUnison>,
    /// Opt-in `--synth-stage-unison`: the Unison knob also plays on the firmware stage waves.
    pub stage_unison: bool,
    /// Opt-in `--synth-unison-sync`: the unison voices of an ANALOG layer start in phase, as the
    /// oscillator phases do in the firmware at key-down (`docs/research/synth-unison-phase.md`).
    pub unison_sync: bool,
    /// Poly Analog layers start on the firmware's voice channels, shared across the three layers,
    /// instead of each layer's own slot (`voice_channels.rs`). Needs the OS update file.
    pub voice_channels: bool,
    /// Channel of the next note-on, set by the engine just before it.
    pub(crate) next_channel: Option<ChannelStart>,
    /// Slot the last note-on with a channel took, read back by the engine.
    pub(crate) channel_slot: Option<usize>,
    /// Stored layer pan of the program, -60 (left) to 60 (right).
    pub layer_pan: i8,
    /// `layer_pan` is heard (`layer_pan.rs`). On by default, `--legacy-synth-layer-pan` turns it
    /// off; a [`SynthLayer::legacy`] layer starts with it off.
    pub layer_pan_law: bool,
    /// Start phases of the voice channels from the OS update file (`p_start_phases.rs`), set with
    /// the switch above; `None` keeps the ASSUMED spread.
    pub stage_unison_phases: Option<std::sync::Arc<p_start_phases::StartPhases>>,
    /// ANALOG category / wave of the decoded oscillator as a modelled firmware stage (`fw_stages.rs`).
    pub strip_stage: Option<FwStage>,
    /// Strip chain only, opt-in (default off): play `strip_stage` (noise, Shape Square, SUPER, MULTI)
    /// with the firmware stage models instead of the decoded legacy waveform.
    pub strip_stages: bool,
    /// Strip chain only, opt-in (default `None`): the derived filter laws of [`fw_filter_law`]. `Some(u)`
    /// replaces the fitted row and type cutoff factors by the one factor `u` on the display Hz
    /// (`--synth-filter-law`). The resonance table position is `fw_resonance`'s.
    pub fw_filter_law: Option<f32>,
    /// Strip chain only, opt-in (default `None` = [`p_type::SUPER_LP24_TYPE_SCALE`] 4.4): the SUPER
    /// wave 0 / LP24 type factor (`--synth-super-lp24`, grid of D113).
    pub super_lp24_scale: Option<f32>,
    /// Strip chain only, default on since D223 (`--legacy-synth-resonance` turns it off): only the
    /// firmware resonance table position of [`fw_filter_law::resonance_position`]; also
    /// under `fw_filter_law`, so the opt-out works with the law on. VERIFIED against the oracle
    /// stage for all 128 knobs (D214). Checks: `native_damping_equals_the_oracle_for_all_128_knobs`,
    /// `position_is_the_settled_oracle_value`.
    pub fw_resonance: bool,
    /// Strip chain with `fw_resonance`, default on since D327 (`--legacy-synth-res-smooth` turns it off): the resonance
    /// table position follows the firmware pass smoother `w9 <- 0.995 w9 + 0.005 w`
    /// ([`fw_res_smoother`], VERIFIED against the oracle) instead of stepping with the knob.
    /// Check: `native_smoother_equals_the_oracle_step_traces`.
    pub fw_res_smooth: bool,
    res_smoother: fw_res_smoother::ResonanceSmoother,
    /// Decoded: the raw `kFltType` of the layer is 3 ("LP+HP"), the stage `0x1257B2`.
    pub filter_raw3: bool,
    /// Opt-in (default `1.0`, `--synth-unison-gain`): factor on the per-voice gain of the analog
    /// unison sum (`1 / sqrt(N)` by default). The hardware lane weights are a unit-norm rotation
    /// (`docs/research/synth-unison-level.md`), the native sum keeps half that power per channel.
    pub unison_gain: f32,
    /// Default since D1314a (`--legacy-synth-unison-weights`): the analog and wavetable unison sums are as
    /// loud as one voice, as the firmware words make them: `unison_gain` is applied to a per-voice
    /// gain of `sqrt(2 / N)` instead of `1 / sqrt(N)` (`synth_tables::unison_voice_gain`).
    /// SAMPLES are not affected.
    pub unison_fw_weights: bool,
    /// FM sounds play Unison as detuned, panned copies (OQ80, opt-in, [`fm_unison`]).
    pub fm_unison: bool,
    /// Opt-in (default off, `--synth-filter-gain`): the filter output is scaled by the oracle gain
    /// of its type ([`filter_gain::filter_gain`], D195).
    pub filter_type_gain: bool,
    /// Opt-in (default off, `--synth-fw-env-law`): the filter envelope and the LFO reach the cutoff
    /// in the semitone domain (`fw_cutoff_env.rs`, oracle composition, D200 / D207): `2^(amount *
    /// 127 / 12 * level)` instead of `2^(amount * 8 * level)`, and `2^(128 lfo_amount lfo / 12)`
    /// instead of `1 + 0.8 lfo_amount lfo` on the Hz cutoff. Strip chain only.
    pub fw_env_law: bool,
    /// Off in `SynthLayer::new`, on from `FirmwareOptions` (`--legacy-synth-fw-env-law-ladder`
    /// turns it off): the envelope law of `fw_env_law` on
    /// Ladder24 layers that run the ladder law, every other filter model unchanged. With the
    /// default 96 semitone sweep the kick of A:18 Shoreline Whl (noise layer, ladder ringing
    /// at resonance 1.0) is 20 dB too quiet (`docs/research/shoreline-kick-env-law.md`).
    pub fw_env_law_ladder: bool,
    /// Default on since D326 (`--legacy-synth-lfo-law` and `SynthLayer::legacy` turn it off): the LFO
    /// moves the cutoff by `128 lfo_amount lfo` semitones (oracle law, D207) instead of
    /// `1 + 0.8 lfo_amount lfo` on the Hz cutoff; the filter envelope keeps its own law. Strip chain only.
    pub fw_lfo_law: bool,
    /// On by default (D1595, `--legacy-synth-lfo-unipolar`): under the firmware LFO law the cutoff LFO only opens the
    /// filter, as the DSP's LFO word does (`fw_lfo_output.rs`).
    pub fw_lfo_unipolar: bool,
    /// On by default (D2026, `--legacy-synth-lfo-pitch-unipolar`): a pitch LFO with any wave but
    /// the triangle only goes up from the note, as the DSP's (`fw_lfo_output::pitch_wave`).
    pub fw_lfo_pitch_unipolar: bool,
    /// On by default (`--legacy-synth-fw-lfo-gen` turns it off): the firmware's LFO wave phases, S&H generator, one-pole
    /// smoother and the program's Master Clock sync (`fw_lfo.rs`, spec s5.1).
    pub fw_lfo_gen: bool,
    /// VERIFIED: a program with LFO Master Clock sync runs its stored division, `floor(17 raw / 128)`
    /// (`docs/research/synth-lfo-law.md` s3, all 128 values). Opt-in
    /// (`--synth-lfo-clock`, D1558); off, the stored free rate runs. Needs no `fw_lfo_gen`.
    /// Checked by `a_synced_program_runs_its_division_without_the_generator`.
    pub lfo_program_clock: bool,
    /// Master Clock division `0..=16` of the loaded program's LFO, `None` when it runs free. Read
    /// with `lfo_program_clock` or `fw_lfo_gen`.
    pub lfo_clock_bin: Option<u8>,
    /// On by default (D1595, `--legacy-synth-filter-drive`): the firmware's Filter Drive stage after the filter (strip chain only,
    /// `fw_voice_drive.rs`).
    pub fw_filter_drive: bool,
    /// Opt-in `--synth-drive-filter-off` (D1595): `fw_filter_drive` also runs on a layer whose
    /// filter is off, with the curve of its stored filter type. ASSUMED: the chip path of a
    /// filter-off layer was not traced, and the two factory programs with every synth layer off
    /// that the stage moves get further from the LLE with it
    /// (`docs/research/synth-five-default-sweep.md`).
    pub fw_drive_filter_off: bool,
    /// Opt-in `--synth-filter-2f`: the low, high and band pass stages of the strip chain run at the
    /// chip's synth rate (`FwCoefs::at_stage_rate`, `docs/research/synth-filter-2f.md`).
    pub fw_filter_2f: bool,
    /// The Ladder24 output gain table from the OS update file (`fw_ladder_makeup.rs`), used under
    /// `fw_filter_drive`.
    pub ladder_makeup: Option<std::sync::Arc<fw_ladder_makeup::LadderMakeup>>,
    /// Default on since D276 (`--no-synth-ladder-law` turns it off): Ladder24 layers run the modelled stage `0x12549D`
    /// at the firmware cutoff position (the linear ramp of the panel knob, [`fw_ladder_law`]) with
    /// the type factor 1.0 instead of the pole matching `from_r` and the fitted 0.8. Strip chain only.
    pub fw_ladder_law: bool,
    /// Off in `SynthLayer::new`, on from `FirmwareOptions` since D363 (`--legacy-synth-ladder-rate`
    /// turns it off; opt-in as `--synth-ladder-rate` before): with the ladder law, the section pole of the
    /// firmware position (`fw_ladder_law::pole_hz_of_position`, in Hz at the stage rate `2F`) is
    /// re-derived for the host rate like the pole-matching path does. Without it the coefficients
    /// written for 86.8 kHz are stepped once per host sample, so the cutoff is `fs / 2F` of the
    /// panel (0.55 at 48 kHz) and the level depends on the host rate (D336).
    pub fw_ladder_rate: bool,
    /// Default on (D337, `--legacy-synth-ladder-step` turns it off): with the ladder law the
    /// section pole is derived for the host rate, scaled by [`fw_ladder_law::COMPAT_POLE_SCALE`]
    /// (the cutoff the D276 clips were fitted at, 48 kHz), so the render does not depend on the
    /// host sample rate. `fw_ladder_rate` replaces the scale by 1.0 (the exact firmware pole).
    pub fw_ladder_host_rate: bool,
    /// Opt-in (D1731, `--synth-ladder-oversample`): on a host below 48 kHz a Ladder24 open past
    /// the host's ceiling steps twice per sample, and from `0.45 fs` splits each sample in two
    /// (`fw_ladder_os.rs`).
    pub fw_ladder_oversample: bool,
    /// Off in `SynthLayer::new`, on from `FirmwareOptions` since D363 (`--legacy-synth-osc-pre-filter`
    /// turns it off; opt-in `--synth-osc-pre-filter`, D340): the oscillator stage constant 0.25
    /// scales the filter input as in the ORG core 2 chain, instead of the filter output. Identical
    /// for a linear filter; the Ladder24 loop saturates, so its ring keeps its own level (0.12 to
    /// 0.2 at the filter output) instead of losing 12 dB (Boxxx kick).
    pub fw_osc_pre_filter: bool,
    /// Opt-in (default off, `--synth-fw-adr-law`, D210): the oracle envelope law of `fw_adr_law.rs`:
    /// the amp attack index of a negative word is scaled by `g / 127` (key byte `g`) per voice and
    /// both decay records are those of the settled tables, with no 0.5 floor (D1153, D1380).
    /// Strip chain only.
    pub fw_adr_law: bool,
    /// Default since D1314a (D237, `--legacy-synth-settled-rates`): the strip chain reads the settled rate
    /// tables (`fw_env_settled.rs`) without the rest of `fw_adr_law`.
    pub settled_rates: bool,
    /// Strip chain only, on by default (D1595, `--legacy-synth-stage3`): a `filter_raw3` layer runs the
    /// modelled stage `0x1257B2` (`fw_stage3.rs`) instead of the `Lp12` stand-in.
    pub fw_stage3: bool,
    /// Strip chain only, opt-in (default off): `Wavetable` layers play the firmware WAVE bank stage
    /// `0x1247B6` (`fw_wave.rs`, 320 of 320 oracle words) instead of the 64-table placeholder. Every
    /// wave plays the one boot table until the per-wave loader is decoded (OQ22).
    pub wave_bank: bool,
    /// `Fm` oscillator only, on by default (D1595, `--legacy-synth-fw-fm`; opt-in D305): the layer plays
    /// `fw_fm::FmProgram` / `FmVoiceStream` (the firmware stages `0x124269` / `0x12453F`,
    /// `synth/fw_fm/`) instead of the ASSUMED two-operator phase-modulation placeholder. Not
    /// validated against a hardware or LLE clip (`docs/research/fm-banks-1-2.md` s9).
    pub fw_fm_voice: bool,
    /// `Fm` oscillator only: the layer-constant program (`FmVoice::select`'s `(bank, category,
    /// wave)` resolved to its P / ARM words and band table), built once by the decoded-layer import
    /// (`synth_params.rs`), not duplicated per voice (TD-05). `None` when the selection has no
    /// captured table. Read only when `fw_fm_voice` is on.
    pub fw_fm_program: Option<FmProgram>,
    /// With `fw_fm_voice`, opt-in (default off, `--synth-fm-phases`): a new note sets the operator
    /// phases as the DSP does (`fw_fm::phases`) instead of starting them at zero. The engine voice
    /// slot takes the firmware voice record of the same number (ASSUMED).
    pub fm_note_phases: bool,
    /// Strip chain only, on by default since D57: the envelope rate indices come straight from the
    /// stored knobs (`strip_knobs`, `fw_knob_laws.rs`: index = knob - 64, VERIFIED run) instead of
    /// the ASSUMED displayed-time search of `strip_map.rs`. Layers without knobs keep the search.
    /// Check: `rate_knobs_are_the_top_byte_minus_64_for_every_adr_id`.
    pub knob_laws: bool,
    /// Default since D1314a (D490, `--legacy-synth-knob-words`): the static cutoff goes through the firmware word
    /// (`fw_knob_words.rs`) instead of the display-Hz strip inverse. Needs the strip chain.
    pub knob_words: bool,
    /// Default since D9999 (`--legacy-synth-fw-cutoff`): the whole firmware cutoff path of the
    /// strip chain: knob word corner, envelope and LFO in semitones, and **no** fitted row, type
    /// or SUPER LP24 factor.
    pub fw_cutoff: bool,
    /// Stored cutoff knob of the loaded program (`None`: built in code).
    pub cutoff_knob: Option<u8>,
    /// Raw envelope knobs of the loaded program (set by the decoded-layer import).
    pub strip_knobs: Option<StripKnobs>,
    /// Envelope times of the loaded program, to tell which were edited since (`env_edit.rs`).
    loaded_env_secs: Option<[f32; 6]>,
    /// Filter model, ON and LP+HP of the loaded program (`sound_init.rs`).
    loaded_filter: Option<(FilterModel, bool, bool)>,
    /// Last `string_release_knob`, so the per-frame path searches the release table once per edit.
    release_knob_memo: Option<(string_release::ReleaseKnobKey, u8)>,
    /// `SAMPLES` oscillator only (default on, D40): pick the 12-tap kernel with the firmware key
    /// rule (`sinc::key_rule::kernel_for_key`) instead of the ASSUMED ratio rule.
    /// VERIFIED: the voice update stores the played key (`[voice + 8]`) and sends the kernel base
    /// `0x9243B = 0xE4000 + 0xC00 k` for `k = key rule(key)` (`tools/arm_sy_voice.py`).
    pub sample_kernel_by_key: bool,
    /// `SAMPLES` oscillator only: zone, step, kernel key, fine tune, Fast Atk start and glide /
    /// vibrato / Legato pitch as the firmware (`docs/research/sample-pitch-census.md`). On by
    /// default since D1769; `--sample-pitch equal` turns it off.
    pub sample_pitch_fw: bool,
    /// With `sample_pitch_fw`: Unison on the sample's neighbouring zones (`sample_unison.rs`).
    /// Opt-in (`--sample-unison-fw`).
    pub sample_unison_fw: bool,
    /// With `sample_pitch_fw`: Mono / Legato octave slots (`sample_follow.rs`). Opt-in
    /// (`--sample-octave-slots-fw`).
    pub sample_slots_fw: bool,
    /// Opt-in: every strike takes a new voice, as the ARM's allocator does
    /// (`docs/research/synth-sustped.md` s4). Off: the voice of the same note is retriggered.
    pub firmware_restrike: bool,
    /// On by default since D1314b: play each stroke through the SY unpacker's tail filter
    /// (`cbin::sample_tail`, which tags the selector and the filter and names their checks; D1317).
    pub sample_deemphasis: bool,
    /// Opt-in `--sample-map-gain`: a sample note's level is the map gains of its file
    /// (`sample_level.rs`) instead of the stroke gain.
    pub sample_map_gain: bool,
    /// The SY's sample loop (`sample_loop.rs`): ring taps over the loop end, and strokes with a
    /// decay field loop and fade. On by default since D1769; `--legacy-sample-loop` turns it off.
    pub sample_loop_fw: bool,
    /// Rows of the firmware's per-voice sample EQ ([`Self::set_sample_voice_eq`]); `None` plays
    /// samples without the band.
    sample_eq: Option<Arc<SampleEqTables>>,
    /// Table of the firmware's velocity low-pass of samples ([`Self::set_sample_vel_filter`]);
    /// `None` plays samples without it.
    sample_vel: Option<Arc<SampleVelTable>>,
    /// The String samples' special release of OS v1.30 (`string_release.rs`). Off by default.
    pub sample_string_release: bool,
    strip_cache: Option<(StripKey, StripParams)>,
    ctrl_counter: u32,
    pub pulse_width: f32,
    /// Table duty of a loaded PURE pulse wave (square, pulse 33, pulse 10), `None` for any other
    /// sound. An explicit panel width edit clears it; Osc Ctrl knob and morph writes do not.
    /// VERIFIED: the ARM writes the width word per wave type (`synth-p-words.csv`, types 3..5).
    /// Checks: `pulse_words_match_the_arm_capture`,
    /// `pulse_widths_are_a_half_a_third_and_a_tenth`.
    pub pure_pulse_width: Option<f32>,
    /// WAVE and PURE pulse sounds ignore Osc Ctrl, as the DSP stages do (OQ67). On by default
    /// since D1314; `--legacy-fixed-osc-ctrl` turns it off.
    pub osc_ctrl_fixed: bool,
    /// Firmware identity of the program's wave for the PURE stages and SYNC pulse words.
    pub pure_wave: Option<PureWave>,
    /// Strip chain: PURE sine, triangle, pulses and SYNC pulses play the firmware stages
    /// (`fw_pure.rs`, VERIFIED; on in `new` and `FirmwareOptions::default()`, off in `legacy`, D1319).
    /// Checks: `sine_and_triangle_match_the_stage_model_golden_grid`,
    /// `pulse_matches_the_stage_model_golden_grid`, `sync_pulses_match_the_stage_model_golden_grid`.
    pub fw_pure_waves: bool,
    /// Strip chain only, on by default since D1314b: Osc Ctrl follows the knob, the LFO and the
    /// oscillator envelope as the ORG core 2 pass builds it (`fw_osc_ctrl.rs`). Implies
    /// `osc_ctrl_fixed`.
    pub fw_osc_ctrl: bool,
    /// Under Osc Ctrl the oscillator envelope velocity scales by the firmware's `G / 128` instead
    /// of the linear velocity (on by default since D1314b; no effect with `osc_env_velocity` off or Env To Pitch).
    pub osc_ctrl_env_fw_velocity: bool,
    pub fm_amount: f32,
    pub fm_ratio: f32,
    pub fm_feedback: f32,
    pub fm_sub_ratio: f32,
    pub fm_sub_amount: f32,
    pub fm_env_amount: f32,
    pub supersaw_detune: f32,
    /// Opt-in: use the laws measured on the Audible Genius lesson clips (`measured.rs`): 16-voice
    /// Super Saw detune, filter envelope depth, decay time constant and Env To Pitch depth.
    /// Default `false` keeps the older scales (`render_hash` unchanged).
    pub measured_laws: bool,
    pub wavetable_index: u8,
    pub wavetable_position: f32,
    pub sample_timbre: SampleTimbre,
    /// SAMPLES Natural / No Dyn / Fast Atk option (`sample_dyn.rs`).
    pub sample_dynamics: SampleDynamics,
    pub filter_model: FilterModel,
    /// Filter implementation (default `Zdf`; `Firmware` is the Core2 stage family of `fw_filter.rs`).
    pub filter_engine: FilterEngine,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub filter_drive: f32,
    pub filter_env_amount: f32,
    /// Keyboard cutoff tracking (`0` = Off, `1` = 1/3, `2` = 2/3, `3` = 1/1).
    pub kb_track: u8,
    pub attack_sec: f32,
    pub decay_sec: f32,
    pub sustain_level: f32,
    pub release_sec: f32,

    // Dedicated filter envelope (ADR). When `filter_env_dedicated` is false the
    // filter envelope mirrors the amp decay (legacy behaviour).
    pub filter_env_dedicated: bool,
    pub filter_env_attack_sec: f32,
    pub filter_env_decay_sec: f32,
    pub filter_env_release_sec: f32,
    /// Velocity -> filter envelope depth (`0..1`; `0` = velocity ignored).
    /// ASSUMED: peak = `1 - amount * (1 - velocity)` (linear); plausible for a
    /// velocity-scaled depth; confirm by comparing filter sweep depth at vel 40 vs 127 on hardware.
    pub filter_env_vel_amount: f32,

    // Voice mode
    /// Unison setting `0..=3`. EMPIRICAL + firmware-VERIFIED voices: `1` = -2/+2 cents, `2` =
    /// -4/-1.32/+1.33/+4, `3` = -6/-2/+2/+6, no centre voice, each voice mostly in one channel;
    /// see `synth_tables::UNISON_VOICES`. Applies to Analog and Wavetable modes. Gap: FM ignores it
    /// although the manual (p.32) gives FM Unison; in Sample mode the detuned copy of the same
    /// recording is an ASSUMED stand-in (the manual, p.35, describes copies of neighbouring
    /// samples, and the cents are the analog ones).
    pub unison: u8,
    pub mono: bool,
    pub legato: bool,
    /// Glide (portamento) in seconds per octave; `0` = off. Constant-rate in pitch: the
    /// manual says "the greater the distance between two notes, the longer the glide".
    /// ASSUMED: linear-in-semitones slew; the seconds-per-octave scale is not measured.
    /// Confirm by recording a one-octave glide at several Glide knob values.
    pub glide_sec: f32,
    /// The firmware's speed for `glide_sec`'s knob (`fw_glide.rs`). On by default since D1314;
    /// `--legacy-glide-law` turns it off.
    pub glide_law: bool,
    /// On by default since D1314b: priority Off returns to the previously pressed key
    /// (`press_order.rs`).
    pub mono_return_law: bool,
    /// On by default since D1706: priority Low and High return only to a key pressed less than
    /// 80 ms before the release (`press_order.rs`).
    pub mono_hold_window: bool,
    /// On by default (`--legacy-synth-mono-restart` turns it off): a Mono or Legato key that takes
    /// a sounding voice restarts its envelopes from their level, as the firmware does
    /// (`mono_restart.rs`).
    pub mono_restart: bool,
    /// On by default since D1706a: a sample note takes the last zone covering its key, whatever
    /// the velocity (`SynthSampleSound::zone_for`).
    pub sample_zone_fw: bool,
    pub note_priority: NotePriority,
    /// Fine + coarse tuning in cents.
    pub pitch_cents: f32,
    /// Amp velocity sensitivity `0..1` (`0` = velocity ignored).
    pub amp_velocity: f32,
    /// `false` bypasses the filter.
    pub filter_on: bool,
    // Oscillator envelope (ADR) modulating Osc Ctrl, or pitch with `osc_env_to_pitch`.
    pub osc_env_attack_sec: f32,
    pub osc_env_decay_sec: f32,
    pub osc_env_release_sec: f32,
    /// Bipolar amount `-1..1`.
    pub osc_env_amount: f32,
    pub osc_env_to_pitch: bool,
    pub osc_env_velocity: bool,
    /// Opt-in (`--synth-osc-env-morph`, D217): under `osc_env_to_pitch` the pitch excursion is the
    /// firmware's `48 * osc_env_dsp_word(amount * 60, true) * level` semitones
    /// (`synth_osc_env_word::osc_env_pitch_semitones`) instead of the `EMPIRICAL` linear depth.
    pub osc_env_fw_pitch: bool,
    /// Opt-in (`--synth-osc-env-linear-attack`, `docs/research/synth-osc-env-attack.md`): the osc
    /// envelope attack is a straight line that reaches full at the displayed time, as on the full
    /// machine, instead of an exponential approach with that time as its constant.
    pub osc_env_linear_attack: bool,
    // Vibrato
    pub vibrato_mode: VibratoMode,
    pub vibrato_rate_hz: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_delay_sec: f32,
    /// Controller value `0..1` for `Wheel`/`Aftertouch`/`Pedal` vibrato modes.
    pub vibrato_ctrl: f32,
    /// Default since D1467 (`--legacy-synth-vibrato-law`): the firmware's depth and delay laws (`fw_vibrato.rs`,
    /// `docs/research/synth-vibrato-law.md`).
    pub fw_vibrato_law: bool,
    /// Live pitch-stick offset in cents, set by the engine pedal router (`0.0` = no bend).
    pub bend_cents: f32,
    /// System menu Fine Tune in cents (`0.0` = concert pitch, the default).
    pub master_tune_cents: f32,
    vib_phase: f32,
    /// Octave offset in octaves (`-3..=3`).
    /// ASSUMED: engine clamp of +/-3 octaves, the widest shift a zone layer reaches. The panel
    /// button stops at +/-1 on a whole-keyboard layer (manual p.28, `SynthUi::octave_limit`); the
    /// per-zone limits are not in the manual. Confirm on hardware.
    pub octave_offset: i8,
    /// New notes clamp `octave_offset` to the firmware's +/-2 instead of +/-3 (OQ79, opt-in).
    pub octave_fw_limit: bool,
    last_freq_hz: f32,

    // LFO Modulation
    pub lfo_shape: LfoShape,
    pub lfo_dest: LfoDestination,
    pub lfo_rate_hz: f32,
    pub lfo_amount: f32,
    lfo_phase: f32,
    lfo_sh_val: f32,
    fw_lfo_state: fw_lfo::FwLfoState,

    // Arpeggiator & Gate
    pub arp_mode: ArpMode,
    pub arp_octave_range: u8,
    /// UP/DOWN walks the whole octave pool and back like the ARM pattern player (see `arp.rs`,
    /// `docs/research/arp-fw-vs-native.md`). On by default since D166; `SynthLayer::legacy` and
    /// `--legacy-arp` turn it off.
    pub arp_firmware_walk: bool,
    /// An accented step adds `ACCENT_KEY_G` to the key byte as the ARM does (`perf.rs`), in place
    /// of the `ASSUMED` velocity boost. On by default since D1314; `--legacy-arp-accent-law` turns
    /// it off.
    pub arp_accent_law: bool,
    /// The firmware walk builds its pool with the ARM's RANGE law (`arp_pool::counted_pool`)
    /// instead of the interpolated span. On since D1314a (`--legacy-synth-arp-range-law`).
    pub arp_range_law: bool,
    /// The ARM's step selector for Arp and Poly, and its step count with KB Sync off
    /// (`arp_step_law.rs`, `docs/research/arp-step-law.md`). On by default since D1668;
    /// `--legacy-synth-arp-step-law` turns it off.
    pub arp_step_law: bool,
    /// The ARM's late first key: within 10 ms after a note-on step the first key of an empty chord
    /// plays that step (`arp_late_key.rs`, `docs/research/arp-late-key.md`). Needs
    /// `arp_step_law`. On by default since D1799; `--legacy-synth-arp-late-key` turns it off.
    pub arp_late_key: bool,
    arp_note_step: Option<arp_late_key::NoteStep>,
    /// Program direction (`0` Up, `1` Down, `2` Up/Down, `3` Random), which Poly also walks
    /// under `arp_step_law`.
    pub arp_direction: u8,
    arp_law_rng: arp_step_law::ArpRng,
    /// Stored RANGE value `0..=127` of the program (`apply_arp_modes`); the firmware walk reads its
    /// span while it still projects onto `arp_octave_range` and `perf.range_extra_thirds`.
    pub arp_range_raw: u8,
    /// Range raw under a Morph, what the firmware walk plays instead of the panel value
    /// (`synth_morph.rs`; `None` without a depth). The panel fields keep the base.
    pub arp_range_morphed: Option<u8>,
    /// Arp / Poly notes end after the firmware gate (2/3 of a step for the plain arpeggio and an
    /// `E` step, see `arp_gate.rs`) instead of lasting to the next step. On by default (D168): the
    /// ARM never writes the pattern object flag after its constructor, so 2/3 is the firmware
    /// state (`docs/research/arp-gate-flag-trace.md`); no hardware clip (OQ32).
    pub arp_firmware_gate: bool,
    /// The first grid point of a Gate pattern, one step before the first counted boundary, takes
    /// pattern position 0 (`perf.rs`). On by default; `--legacy-gate-pattern-start` turns it off.
    pub gate_pattern_start: bool,
    pub arp_rate_bpm: f32,
    arp_step: usize,
    arp_sample_counter: f32,
    held_keys: [bool; 128],
    held_velocities: [u8; 128],
    held_gains: [f32; 128],
    press_order: press_order::PressOrder,
    arp_active_notes: [Option<u8>; MAX_SYNTH_VOICES],
    /// Extern mode: the arpeggiator records MIDI events (`arp_midi.rs`).
    arp_midi: arp_midi::ArpMidi,
    arp_rng: u32,
    /// Gate, Pattern, KB Hold, KB Sync and Master Clock sync (`perf.rs`).
    pub perf: PerfState,

    // Pre-decoded multisample instrument (`SAMPLES` mode)
    sample_sound: Option<Arc<SynthSampleSound>>,
    /// The bank loaded before the last change, while voices still read it. It stays until the
    /// next change, so the audio thread never drops the last reference.
    retired_sample: Option<Arc<SynthSampleSound>>,
    /// `--legacy-sound-change-cut`: a new bank stops every voice.
    ///
    /// VERIFIED (ARM harness, `tools/arm_program_switch.py`,
    /// `docs/research/program-change-voices.md`): a program change writes no word of a sounding
    /// voice and sends its release at key up.
    pub cut_on_sound_change: bool,
    /// Shared sinc kernels for `SAMPLES` playback, built at construction (TD-08).
    sinc_kernels: Arc<crate::sinc::SincKernelSet>,

    /// [`SYNTH_POOL_VOICES`] slots, of which [`Self::voice_limit`] are used (heap: see
    /// `uni_stages`).
    voices: Vec<SynthVoice>,
    /// A `SAMPLES` layer with no sample sounds nothing, as the firmware (D1759). `false` is the
    /// old sawtooth stand-in (`--legacy-synth-sample-silence`).
    ///
    /// VERIFIED (run): the ARM posts no sample voice when the program's sample is not on flash, checked by
    /// `tests::a_layer_b_sample_starts_a_voice_only_when_its_file_is_on_the_flash` in
    /// `crates/nord-lle/tests/sample_voice_fw.rs` (`sample-sy-slots.md` s4b).
    pub sample_silence: bool,
    /// The ARM's shared voice pool, on by default (`--legacy-synth-voice-pool` turns it off).
    /// Set with [`Self::set_fw_voice_pool`].
    pub(crate) fw_voice_pool: bool,
    /// Audio frame of the next sample, set by the engine each chunk (`voice_pool.rs`).
    pub(crate) age_frame: u64,
    /// Set while a note starts from inside the render (the arpeggiator).
    age_in_render: bool,
    /// Per voice, the stage states of the other lane and oscillator under `stage_unison`
    /// (heap: too large for the layer value; allocated here, never on the audio path).
    uni_stages: Vec<[FwStageState; 3]>,
    /// Per voice, the host rate converters of `stage` and `uni_stages` (heap, as `uni_stages`:
    /// kept off the voice value, TD-05).
    stage_rings: Vec<[fw_stages::HostRing; 4]>,
    /// Section outputs of the velocity low-pass, one per voice slot (`sample_vel`).
    sample_vel_state: Vec<sample_vel::VelState>,
    /// Per voice, what its octave slots have read (`sample_slot.rs`).
    sample_slot_reads: Vec<sample_slot::SlotReads>,
    /// Frames rendered so far: the clock the idle stage lanes run on (`lane_phases.rs`).
    lane_clock: u64,
}

impl SynthLayer {
    /// A layer on the legacy engine chain: no strip chain, no stage oscillators, no P table.
    /// `new` is the firmware default (D22); this is the A/B reference and what the legacy-path
    /// tests build on.
    pub fn legacy(sample_rate: f32) -> Self {
        Self {
            chain: SynthChain::Legacy,
            p_table: None,
            strip_stages: false,
            fw_filter_law: None,
            fw_vibrato_law: false,
            super_lp24_scale: None,
            fw_resonance: false,
            fw_res_smooth: false,
            fw_pure_waves: false,
            res_smoother: fw_res_smoother::ResonanceSmoother::default(),
            filter_raw3: false,
            unison_gain: 1.0,
            unison_fw_weights: false,
            fm_unison: false,
            filter_type_gain: false,
            fw_env_law: false,
            fw_env_law_ladder: false,
            fw_lfo_law: false,
            fw_lfo_unipolar: false,
            fw_lfo_pitch_unipolar: false,
            fw_lfo_gen: false,
            lfo_phase: 0.0,
            lfo_program_clock: false,
            lfo_clock_bin: None,
            fw_filter_drive: false,
            fw_drive_filter_off: false,
            fw_filter_2f: false,
            fw_ladder_law: false,
            fw_ladder_rate: false,
            fw_ladder_host_rate: true,
            fw_ladder_oversample: false,
            fw_osc_pre_filter: false,
            fw_adr_law: false,
            settled_rates: false,
            layer_pan_law: false,
            fw_stage3: false,
            firmware_velocity: false,
            arp_firmware_walk: false,
            arp_range_law: false,
            fw_voice_pool: false,
            sample_silence: false,
            knob_words: false,
            arp_accent_law: false,
            arp_late_key: false,
            arp_firmware_gate: false,
            gate_pattern_start: false,
            glide_law: false,
            osc_ctrl_fixed: false,
            fw_osc_ctrl: false,
            osc_ctrl_env_fw_velocity: false,
            mono_return_law: false,
            mono_hold_window: false,
            mono_restart: false,
            sample_zone_fw: false,
            sample_deemphasis: false,
            sample_map_gain: false,
            sample_pitch_fw: false,
            sample_loop_fw: false,
            sample_eq: None,
            sample_vel: None,
            sample_string_release: false,
            fw_fm_voice: false,
            ..Self::new(sample_rate)
        }
    }

    pub fn new(sample_rate: f32) -> Self {
        p_unison::stage_unison(0);
        fw_stages::prepare_host_rate();
        // Warm up the static mipmapped wavetable bank at construction time so render_frame never initializes it.
        let _ = wavetable_bank();
        let mut layer = Self {
            sample_rate: sample_rate.max(8000.0),
            osc_mode: SynthOscMode::Analog,
            waveform: VaWaveform::Saw,
            saw_model: SawModel::Classic,
            fw_osc_stage_rate: false,
            gain_dezipper: false,
            measured_tick: true,
            chain: SynthChain::FirmwareStrip,
            strip_key_velocity: true,
            firmware_velocity: true,
            strip_shape: None,
            fw_shape_waves: false,
            fw_rare_waves: false,
            p_block: None,
            p_table: Some(PTable::FITTED),
            p_wave: PWave::Other,
            lle_level: None,
            stage_words: None,
            stage_unison_words: None,
            stage_unison: false,
            unison_sync: false,
            voice_channels: false,
            next_channel: None,
            channel_slot: None,
            layer_pan: 0,
            layer_pan_law: true,
            stage_unison_phases: None,
            ladder_makeup: None,
            strip_stage: None,
            strip_stages: true,
            fw_filter_law: None,
            super_lp24_scale: None,
            fw_resonance: true,
            fw_res_smooth: true,
            res_smoother: fw_res_smoother::ResonanceSmoother::default(),
            filter_raw3: false,
            unison_gain: 1.0,
            unison_fw_weights: true,
            fm_unison: false,
            filter_type_gain: false,
            fw_env_law: false,
            fw_env_law_ladder: false,
            fw_lfo_law: true,
            fw_lfo_unipolar: true,
            fw_lfo_pitch_unipolar: true,
            fw_lfo_gen: true,
            lfo_program_clock: false,
            lfo_clock_bin: None,
            fw_filter_drive: true,
            fw_drive_filter_off: false,
            fw_filter_2f: false,
            fw_ladder_law: true,
            fw_ladder_rate: false,
            fw_ladder_host_rate: true,
            fw_ladder_oversample: false,
            fw_osc_pre_filter: false,
            fw_adr_law: false,
            settled_rates: true,
            fw_stage3: true,
            wave_bank: false,
            fw_fm_voice: true,
            fw_fm_program: None,
            fm_note_phases: false,
            knob_laws: true,
            knob_words: true,
            fw_cutoff: true,
            cutoff_knob: None,
            strip_knobs: None,
            loaded_env_secs: None,
            loaded_filter: None,
            release_knob_memo: None,
            sample_kernel_by_key: true,
            sample_pitch_fw: true,
            sample_unison_fw: false,
            sample_slots_fw: false,
            firmware_restrike: false,
            sample_deemphasis: true,
            sample_map_gain: false,
            sample_loop_fw: true,
            sample_eq: None,
            sample_vel: None,
            sample_string_release: false,
            osc_shape_category: false,
            strip_cache: None,
            ctrl_counter: 0,
            pulse_width: 0.5,
            pure_pulse_width: None,
            osc_ctrl_fixed: true,
            pure_wave: None,
            fw_pure_waves: true,
            fw_osc_ctrl: true,
            osc_ctrl_env_fw_velocity: true,
            fm_amount: 0.35,
            fm_ratio: 2.0,
            fm_feedback: 0.0,
            fm_sub_ratio: 3.0,
            fm_sub_amount: 0.0,
            fm_env_amount: 0.35,
            supersaw_detune: 0.3,
            measured_laws: false,
            wavetable_index: 0,
            wavetable_position: 0.0,
            sample_timbre: SampleTimbre::Off,
            sample_dynamics: SampleDynamics::Natural,
            filter_model: FilterModel::Ladder24,
            filter_engine: FilterEngine::Zdf,
            cutoff_hz: 2400.0,
            resonance: 0.3,
            filter_drive: 0.2,
            filter_env_amount: 0.0,
            kb_track: 0,
            attack_sec: 0.005,
            decay_sec: 0.3,
            sustain_level: 0.7,
            release_sec: 0.25,

            filter_env_dedicated: false,
            filter_env_attack_sec: 0.005,
            filter_env_decay_sec: 0.3,
            filter_env_release_sec: 0.25,
            filter_env_vel_amount: 0.0,

            unison: 0,
            mono: false,
            legato: false,
            glide_sec: 0.0,
            glide_law: true,
            mono_return_law: true,
            mono_hold_window: true,
            mono_restart: true,
            sample_zone_fw: true,
            note_priority: NotePriority::Off,
            pitch_cents: 0.0,
            amp_velocity: 1.0,
            filter_on: true,
            osc_env_attack_sec: 0.005,
            osc_env_decay_sec: 0.3,
            osc_env_release_sec: 0.25,
            osc_env_amount: 0.0,
            osc_env_to_pitch: false,
            osc_env_velocity: false,
            osc_env_fw_pitch: false,
            osc_env_linear_attack: false,
            vibrato_mode: VibratoMode::Off,
            vibrato_rate_hz: 5.0,
            vibrato_depth_cents: 0.0,
            vibrato_delay_sec: 0.0,
            vibrato_ctrl: 0.0,
            fw_vibrato_law: true,
            bend_cents: 0.0,
            master_tune_cents: 0.0,
            vib_phase: 0.0,
            octave_offset: 0,
            octave_fw_limit: false,
            last_freq_hz: 0.0,

            lfo_shape: LfoShape::Triangle,
            lfo_dest: LfoDestination::FilterCutoff,
            lfo_rate_hz: 3.5,
            lfo_amount: 0.0,
            lfo_phase: 0.0,
            lfo_sh_val: 0.0,
            fw_lfo_state: fw_lfo::FwLfoState::default(),

            arp_mode: ArpMode::Off,
            arp_octave_range: 1,
            arp_firmware_walk: true,
            arp_range_law: true,
            arp_step_law: true,
            arp_late_key: true,
            arp_note_step: None,
            arp_direction: 0,
            arp_law_rng: Default::default(),
            arp_accent_law: true,
            arp_range_raw: 0,
            arp_range_morphed: None,
            arp_firmware_gate: true,
            gate_pattern_start: true,
            arp_rate_bpm: 120.0,
            arp_step: 0,
            arp_sample_counter: 0.0,
            held_keys: [false; 128],
            held_velocities: [0; 128],
            held_gains: [1.0; 128],
            press_order: Default::default(),
            arp_active_notes: [None; MAX_SYNTH_VOICES],
            arp_midi: Default::default(),
            arp_rng: 0xA341_316C,
            perf: PerfState::default(),

            sample_sound: None,
            retired_sample: None,
            cut_on_sound_change: false,
            sinc_kernels: sample_osc::shared_sinc_kernels(),

            voices: vec![SynthVoice::default(); SYNTH_POOL_VOICES],
            fw_voice_pool: true,
            sample_silence: true,
            age_frame: 0,
            age_in_render: false,
            uni_stages: vec![Default::default(); SYNTH_POOL_VOICES],
            stage_rings: vec![Default::default(); SYNTH_POOL_VOICES],
            sample_vel_state: vec![Default::default(); SYNTH_POOL_VOICES],
            sample_slot_reads: vec![Default::default(); SYNTH_POOL_VOICES],
            lane_clock: 0,
        };
        // The generator starts where a program load puts it.
        layer.restart_lfo_on_load();
        layer
    }

    /// Loads or clears a pre-decoded multisample instrument for `SynthOscMode::Sample`.
    /// Call outside the audio thread; playback reads the shared immutable buffer without locking or allocating.
    pub fn load_sample(&mut self, sound: Option<Arc<SynthSampleSound>>) {
        drop(self.replace_sample(sound));
    }

    /// [`Self::load_sample`] that returns the previous bank (see `PianoLayer::replace_sound`).
    pub fn replace_sample(
        &mut self,
        sound: Option<Arc<SynthSampleSound>>,
    ) -> Option<Arc<SynthSampleSound>> {
        let same = match (&self.sample_sound, &sound) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if same {
            return std::mem::replace(&mut self.sample_sound, sound);
        }
        // Voices that play no sample end, as do those of an even older bank.
        let keep = !self.cut_on_sound_change;
        let kept = |v: &SynthVoice| keep && v.active && !v.retired && v.reads_bank;
        if !self.voices.iter().any(kept) {
            // a bank already retired keeps its voices
            for v in &mut self.voices {
                v.active &= keep && v.retired;
            }
            return std::mem::replace(&mut self.sample_sound, sound);
        }
        for v in &mut self.voices {
            let keeps = kept(v);
            v.active = keeps;
            v.retired = keeps;
        }
        let old = std::mem::replace(&mut self.sample_sound, sound);
        std::mem::replace(&mut self.retired_sample, old)
    }

    /// Returns the name of the currently loaded multisample sound, if any.
    pub fn loaded_sample_name(&self) -> Option<&str> {
        self.sample_sound.as_ref().map(|s| s.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_layer_has_all_voices_idle() {
        let s = SynthLayer::new(48_000.0);
        assert_eq!(s.voice_limit(), SYNTH_POOL_VOICES);
        assert!(s.voices.iter().all(|v| !v.active));
        assert_eq!(FM_RATIOS.len(), 16);
    }
}
