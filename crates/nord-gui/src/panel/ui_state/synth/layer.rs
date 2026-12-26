//! Per-layer values of every Synth control, as the panel shows them.
//!
//! The panel cannot read the engine (the DSP thread owns it), so each layer keeps its own copy
//! of the control values. `emit_all` / `emit_osc` turn a copy into [`SynthParam`] writes; the
//! defaults equal `SynthLayer::new` (see the test), so an untouched panel leaves sounds alone.

use nord_core::synth::{SynthOscMode, PATTERN_PRESETS};

/// Attack / Decay / Release times in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Env {
    pub attack: f32,
    pub decay: f32,
    pub release: f32,
}

impl Default for Env {
    /// Equals the engine's envelope defaults (`SynthLayer::new`).
    fn default() -> Self {
        Self {
            attack: 0.005,
            decay: 0.3,
            release: 0.25,
        }
    }
}

/// Every control value of one Synth layer.
#[derive(Debug, Clone, PartialEq)]
pub struct SynthLayerUi {
    // Oscillators
    pub sample_mode: bool,
    /// Index into `WAVE_TYPES`.
    pub wave_type: u8,
    pub wave_cat: u8,
    pub wave_idx: u8,
    pub fm_algo: u8,
    pub osc_ctrl: f32,
    pub pitch_semi: i8,
    pub fine_cents: i8,
    pub sample_bright: bool,
    /// Natural / No Dyn / Fast Atk / both (`SampleDynamics::from_index`, the stored `kSmpDynamic`
    /// word `0..=3`; a program load fills it, the panel dial steps through the three listed
    /// options only).
    pub sample_dyn: u8,
    pub osc_env: Env,
    pub osc_env_amt: f32,
    pub env_to_pitch: bool,
    pub osc_vel: bool,
    // Filter and amp
    pub filter_type: u8,
    pub kb_track: u8,
    pub drive: u8,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub filter_env_amt: f32,
    pub filter_env: Env,
    pub filter_vel: bool,
    pub amp_env: Env,
    pub amp_vel: u8,
    // LFO
    pub lfo_shape: u8,
    pub lfo_dest: u8,
    pub lfo_rate_hz: f32,
    pub lfo_amt: f32,
    pub lfo_sync: bool,
    pub lfo_div: u8,
    // Voice
    pub voice: u8,
    pub priority: u8,
    pub glide: f32,
    pub unison: u8,
    // Vibrato
    pub vib_mode: u8,
    pub vib_rate: f32,
    /// Panel scale `0..=10`.
    pub vib_amount: f32,
    pub vib_delay: u8,
    // Arpeggiator / Gate
    pub arp_run: bool,
    pub arp_kind: u8,
    pub arp_dir: u8,
    pub zigzag: bool,
    /// Range knob in octaves `1..=4`, in steps of 1/3 octave (manual p.35).
    pub arp_range: f32,
    pub gate_env: f32,
    pub arp_rate: f32,
    pub arp_sync: bool,
    pub arp_div: u8,
    pub pattern_on: bool,
    pub pattern_preset: u8,
    /// Pattern length `2..=16` (the preset's, or the custom one once edited).
    pub pattern_len: u8,
    /// Cursor of the pattern edit pages (the step Gate / Accent / Pan edit).
    pub pattern_cursor: u8,
    /// The custom pattern plays instead of preset `pattern_preset` (set by the first edit).
    pub pattern_custom: bool,
    /// Gate length per step in eighths of a step, `0` = rest.
    pub step_gate: [u8; 16],
    /// Step is tied into the next one (gate code `Q`; only a full-step gate can tie).
    pub step_tie: [bool; 16],
    pub step_accent: [bool; 16],
    /// Pan per step: 0 Left, 1 Center, 2 Right.
    pub step_pan: [u8; 16],
    pub kb_sync: bool,
    pub kb_hold_exclude: bool,
    // Strip
    pub octave: i8,
    /// KB ZONE position (`kb_zone::POSITIONS`, `0` = every zone, the engine default).
    pub kb_zone: u8,
    /// Aux KB LED: the layer is played by the aux keyboard (UI value until telemetry reads back).
    pub aux: bool,
    /// EXTERN (Shift+Mode): the layer sends MIDI out instead of rendering audio (manual p.46).
    pub extern_on: bool,
    /// Extern dial values: CC VAL 1, CC VAL 2, PROGRAM (engine defaults 0, 0, 0).
    pub extern_vals: [u8; 3],
}

impl Default for SynthLayerUi {
    fn default() -> Self {
        Self {
            sample_mode: false,
            wave_type: 0,
            wave_cat: 0,
            wave_idx: 2,
            fm_algo: 0,
            osc_ctrl: 0.3,
            pitch_semi: 0,
            fine_cents: 0,
            sample_bright: false,
            sample_dyn: 0,
            osc_env: Env::default(),
            osc_env_amt: 0.0,
            env_to_pitch: false,
            osc_vel: false,
            filter_type: 0,
            kb_track: 0,
            drive: 1,
            cutoff_hz: 2400.0,
            resonance: 0.3,
            filter_env_amt: 0.0,
            filter_env: Env::default(),
            filter_vel: false,
            amp_env: Env::default(),
            amp_vel: 3,
            lfo_shape: 0,
            lfo_dest: 0,
            lfo_rate_hz: 3.5,
            lfo_amt: 0.0,
            lfo_sync: false,
            lfo_div: 4,
            voice: 0,
            priority: 0,
            glide: 0.0,
            unison: 0,
            vib_mode: 0,
            vib_rate: 5.0,
            vib_amount: 0.0,
            vib_delay: 0,
            arp_run: false,
            arp_kind: 0,
            arp_dir: 0,
            zigzag: false,
            arp_range: 1.0,
            gate_env: 0.5,
            arp_rate: 120.0,
            arp_sync: false,
            arp_div: 4,
            pattern_on: false,
            pattern_preset: 0,
            pattern_len: PATTERN_PRESETS[0].len,
            pattern_cursor: 0,
            pattern_custom: false,
            step_gate: PATTERN_PRESETS[0].steps,
            step_tie: PATTERN_PRESETS[0].tie,
            step_accent: [false; 16],
            step_pan: [1; 16],
            kb_sync: false,
            kb_hold_exclude: false,
            octave: 0,
            kb_zone: 0,
            aux: false,
            extern_on: false,
            extern_vals: [0; 3],
        }
    }
}

impl SynthLayerUi {
    /// Selects `mode` (the current wave type stays when it already belongs to it).
    pub fn set_osc_mode(&mut self, mode: SynthOscMode) {
        if self.osc_mode() == mode {
            return;
        }
        self.sample_mode = mode == SynthOscMode::Sample;
        match mode {
            SynthOscMode::Sample => {}
            SynthOscMode::Analog => self.wave_type = 0,
            SynthOscMode::Fm => self.wave_type = 1,
            SynthOscMode::Wavetable => self.wave_type = 3,
        }
    }

    /// Engine oscillator mode of the current selection.
    pub fn osc_mode(&self) -> SynthOscMode {
        if self.sample_mode {
            return SynthOscMode::Sample;
        }
        match self.wave_type {
            1 | 2 => SynthOscMode::Fm,
            3 => SynthOscMode::Wavetable,
            _ => SynthOscMode::Analog,
        }
    }

    /// Drive step (`0..=3`) as the engine's `0..=1` value.
    pub fn drive_value(&self) -> f32 {
        f32::from(self.drive.min(3)) / 3.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_follows_type_and_sample_flag() {
        let mut u = SynthLayerUi::default();
        assert_eq!(u.osc_mode(), SynthOscMode::Analog);
        u.wave_type = 1;
        assert_eq!(u.osc_mode(), SynthOscMode::Fm);
        u.wave_type = 3;
        assert_eq!(u.osc_mode(), SynthOscMode::Wavetable);
        u.sample_mode = true;
        assert_eq!(u.osc_mode(), SynthOscMode::Sample);
    }
}
