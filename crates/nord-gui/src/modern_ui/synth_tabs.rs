//! Env / LFO / Arp / vibrato tab values of one Synth layer (manual p.30-37).
//!
//! The Modern UI Synth bay shows these for the focused layer. Layer A keeps them in the flat
//! fields of [`ModernUiState`] (the same fields the footer and presets already use), layers B and
//! C in `ModernUiState::synth_view[..].tabs`; [`SynthTabs::from_modern`] / [`SynthTabs::store`]
//! move layer A in and out, [`SynthTabs::from_decoded`] fills any layer from a loaded program.

use super::arp_pattern::ArpPattern;
use super::state::ModernUiState;
use super::synth_arp::SynthArp;
use super::synth_env::SynthEnv;
use super::synth_filter::SynthFilter;
use super::synth_voice::SynthVoiceView;
use nord_core::cbin::SynthLayerDecoded;
use nord_core::synth_types::{ArpMode, LfoDestination, LfoShape};

/// Index no chip or select option has: nothing is lit and the select shows "—".
pub(super) const NONE_IDX: usize = usize::MAX;

/// LFO Rate knob range `0.1 .. 20 Hz` (`0.1 + knob * 19.9`, sent by the LFO Rate knob).
const LFO_MIN_HZ: f32 = 0.1;
const LFO_SPAN_HZ: f32 = 19.9;

/// Chip index of an LFO shape (`Tri`, `Saw`, `Sqr`, `S&H`); the ramp-down shape has no chip.
fn lfo_shape_idx(shape: LfoShape) -> usize {
    match shape {
        LfoShape::Triangle => 0,
        LfoShape::Saw => 1,
        LfoShape::Square => 2,
        LfoShape::SampleAndHold => 3,
        LfoShape::SawDown => NONE_IDX,
    }
}

/// Chip index of an LFO destination (`Flt`, `Osc`, `Ctrl`); LFO off has no chip.
fn lfo_dest_idx(dest: LfoDestination) -> usize {
    match dest {
        LfoDestination::FilterCutoff => 0,
        LfoDestination::OscPitch => 1,
        LfoDestination::OscCtrl => 2,
        LfoDestination::Off => NONE_IDX,
    }
}

/// Vibrato select index (`Off`, `Wheel`, `AT`, `Delay`) of the stored source `0` none, `1` ON,
/// `2` DLY, `3` WHL, `4` A.T., `5` PED; ON and PED are not offered by the select.
fn vibrato_idx(stored: u8) -> usize {
    match stored {
        0 => 0,
        3 => 1,
        4 => 2,
        2 => 3,
        _ => NONE_IDX,
    }
}

/// The tab values of one layer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SynthTabs {
    pub osc_env_amt: f32,
    pub mod_atk: f32,
    pub mod_dec: f32,
    pub mod_to_pitch: bool,
    pub lfo_shape_idx: usize,
    pub lfo_dest_idx: usize,
    pub lfo_rate: f32,
    pub lfo_amt: f32,
    pub lfo_sync: bool,
    pub arp_run: bool,
    /// The mode Run switches back on (the stored one; Up on an untouched layer).
    pub arp_mode: ArpMode,
    pub arp_kb_sync: bool,
    pub arp_mst_clk: bool,
    pub arp_range_oct: u8,
    pub arp_pattern: ArpPattern,
    pub vibrato_idx: usize,
    pub priority_idx: usize,
    pub filter: SynthFilter,
    pub voice: SynthVoiceView,
    pub env: SynthEnv,
    pub arp: SynthArp,
}

impl Default for SynthTabs {
    /// The engine's values of an untouched layer (`SynthLayer::new`), as in `ModernUiState::new`.
    fn default() -> Self {
        Self {
            osc_env_amt: 0.0,
            mod_atk: 0.005,
            mod_dec: 0.3,
            mod_to_pitch: false,
            lfo_shape_idx: 0,
            lfo_dest_idx: 0,
            lfo_rate: (3.5 - LFO_MIN_HZ) / LFO_SPAN_HZ,
            lfo_amt: 0.0,
            lfo_sync: false,
            arp_run: false,
            arp_mode: ArpMode::Up,
            arp_kb_sync: false,
            arp_mst_clk: false,
            arp_range_oct: 1,
            arp_pattern: ArpPattern::default(),
            vibrato_idx: 0,
            priority_idx: 0,
            filter: SynthFilter::default(),
            voice: SynthVoiceView::default(),
            env: SynthEnv::default(),
            arp: SynthArp::default(),
        }
    }
}

impl SynthTabs {
    /// Layer A: the flat fields of the Modern UI state.
    pub fn from_modern(m: &ModernUiState) -> Self {
        Self {
            osc_env_amt: m.osc_env_amt,
            mod_atk: m.mod_atk,
            mod_dec: m.mod_dec,
            mod_to_pitch: m.mod_to_pitch,
            lfo_shape_idx: m.lfo_shape_idx,
            lfo_dest_idx: m.lfo_dest_idx,
            lfo_rate: m.lfo_rate,
            lfo_amt: m.lfo_amt,
            lfo_sync: m.lfo_sync,
            arp_run: m.arp_run,
            arp_mode: m.arp_mode,
            arp_kb_sync: m.arp_kb_sync,
            arp_mst_clk: m.arp_mst_clk,
            arp_range_oct: m.arp_range_oct,
            arp_pattern: m.arp_pattern,
            vibrato_idx: m.synth_vibrato_idx,
            priority_idx: m.synth_priority_idx,
            filter: m.synth_filter,
            voice: m.synth_voice,
            env: m.synth_env,
            arp: m.synth_arp,
        }
    }

    /// Writes layer A back into the flat fields.
    pub fn store(&self, m: &mut ModernUiState) {
        m.osc_env_amt = self.osc_env_amt;
        m.mod_atk = self.mod_atk;
        m.mod_dec = self.mod_dec;
        m.mod_to_pitch = self.mod_to_pitch;
        m.lfo_shape_idx = self.lfo_shape_idx;
        m.lfo_dest_idx = self.lfo_dest_idx;
        m.lfo_rate = self.lfo_rate;
        m.lfo_amt = self.lfo_amt;
        m.lfo_sync = self.lfo_sync;
        m.arp_run = self.arp_run;
        m.arp_mode = self.arp_mode;
        m.arp_kb_sync = self.arp_kb_sync;
        m.arp_mst_clk = self.arp_mst_clk;
        m.arp_range_oct = self.arp_range_oct;
        m.arp_pattern = self.arp_pattern;
        m.synth_vibrato_idx = self.vibrato_idx;
        m.synth_priority_idx = self.priority_idx;
        m.synth_filter = self.filter;
        m.synth_voice = self.voice;
        m.synth_env = self.env;
        m.synth_arp = self.arp;
    }

    /// The values a loaded program stores for one layer.
    pub fn from_decoded(l: &SynthLayerDecoded) -> Self {
        Self {
            osc_env_amt: l.osc_env_amount.clamp(-1.0, 1.0),
            mod_atk: (l.osc_env_attack_ms / 1000.0).clamp(0.0005, 60.0),
            mod_dec: (l.osc_env_decay_ms / 1000.0).clamp(0.0005, 60.0),
            mod_to_pitch: l.osc_env_to_pitch,
            lfo_shape_idx: lfo_shape_idx(l.lfo_shape),
            lfo_dest_idx: lfo_dest_idx(l.lfo_dest),
            lfo_rate: ((l.lfo_rate_hz - LFO_MIN_HZ) / LFO_SPAN_HZ).clamp(0.0, 1.0),
            lfo_amt: l.lfo_amount.clamp(0.0, 1.0),
            lfo_sync: l.lfo_mst_clk,
            arp_run: l.arp_enabled,
            arp_mode: nord_core::synth_params_arp::engine_arp_mode(&SynthLayerDecoded {
                arp_enabled: true,
                ..*l
            }),
            arp_kb_sync: l.arp.kb_sync,
            arp_mst_clk: l.arp.mst_clk,
            arp_range_oct: (1 + l.arp.range_thirds() / 3).clamp(1, 4),
            arp_pattern: ArpPattern::from_decoded(l),
            vibrato_idx: vibrato_idx(l.vibrato_mode),
            priority_idx: usize::from(l.voice_priority.min(2)),
            filter: SynthFilter::from_decoded(l),
            voice: SynthVoiceView::from_decoded(l),
            env: SynthEnv::from_decoded(l),
            arp: SynthArp::from_decoded(l),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_equals_a_fresh_modern_state() {
        assert_eq!(
            SynthTabs::default(),
            SynthTabs::from_modern(&ModernUiState::new(false))
        );
    }

    #[test]
    fn layer_a_round_trips_through_the_flat_fields() {
        let mut m = ModernUiState::new(false);
        let mut t = SynthTabs::from_modern(&m);
        t.lfo_rate = 0.9;
        t.arp_range_oct = 4;
        t.vibrato_idx = 3;
        t.store(&mut m);
        assert_eq!(m.lfo_rate, 0.9);
        assert_eq!(SynthTabs::from_modern(&m), t);
    }

    #[test]
    fn values_without_a_chip_light_nothing() {
        let l = SynthLayerDecoded {
            lfo_shape: LfoShape::SawDown,
            lfo_dest: LfoDestination::Off,
            vibrato_mode: 5,
            ..Default::default()
        };
        let t = SynthTabs::from_decoded(&l);
        assert_eq!(
            (t.lfo_shape_idx, t.lfo_dest_idx, t.vibrato_idx),
            (NONE_IDX, NONE_IDX, NONE_IDX)
        );
    }
}
