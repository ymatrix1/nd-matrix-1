//! The panel view of a stored FX block: what the bay shows after a program or preset load.

use super::chain::{ChainUi, Tone};
use super::tables::{self, DELAY_FX, MOD1, MOD2, REVERB};
use nord_core::cbin::FxDecoded;
use nord_core::engine::Stage4Engine;
use nord_core::fx::{LayerFxChain, ReverbColor};

/// Any host rate: only the parameters are read back, no audio runs through the scratch chain.
const SCRATCH_RATE_HZ: f32 = 48_000.0;

fn mst_step(beats: Option<f32>) -> usize {
    (1..tables::MST_LABELS.len())
        .find(|&i| tables::mst_beats(i) == beats)
        .filter(|_| beats.is_some())
        .unwrap_or(0)
}

impl ChainUi {
    /// The view of `dec`, read back from a chain loaded as the engine loads it
    /// (`Stage4Engine::apply_fx_chain`). Mod, Delay, Compressor and Reverb keep their stored knob
    /// values while off, so switching one on brings them back; Amp / EQ off is neutral. Allocates
    /// (UI thread only).
    pub fn from_decoded(dec: &FxDecoded) -> Self {
        let mut all = dec.clone();
        all.mod1_enabled = true;
        all.mod2_enabled = true;
        all.comp_enabled = true;
        all.delay_enabled = true;
        all.reverb_enabled = true;
        let mut fx = LayerFxChain::new(SCRATCH_RATE_HZ);
        Stage4Engine::apply_fx_chain(&mut fx, &all);
        let base = Self::default();
        Self {
            mod1_on: dec.mod1_enabled,
            mod1_sel: MOD1
                .iter()
                .position(|c| c.engine == Some(fx.mod1_type))
                .unwrap_or(base.mod1_sel),
            mod1_rate: fx.mod1_rate_hz,
            mod1_amount: fx.mod1_amount,
            mod1_ped: fx.mod1_ped,
            mod1_mst: mst_step(fx.mod1_sync_beats),
            mod2_on: dec.mod2_enabled,
            mod2_sel: MOD2
                .iter()
                .position(|c| c.engine == Some(fx.mod2_type))
                .unwrap_or(base.mod2_sel),
            mod2_rate: fx.mod2_rate_hz,
            mod2_amount: fx.mod2_amount,
            amp_on: dec.amp_enabled,
            cabinet: fx.amp_cabinet,
            amp_variation: fx.amp_variation,
            drive: fx.drive_amount,
            bass: fx.eq_bass_db,
            mid: fx.eq_mid_db,
            mid_freq: fx.eq_mid_freq_hz,
            treble: fx.eq_treble_db,
            res: fx.eq_filter_res / 10.0,
            comp_on: dec.comp_enabled,
            comp_amount: fx.comp_amount,
            comp_fast: fx.comp_fast,
            delay_on: dec.delay_enabled,
            tempo_ms: fx.delay_time_ms,
            mst: mst_step(fx.delay_sync_beats),
            feedback: fx.delay_feedback,
            delay_mix: fx.delay_mix,
            delay_fx: DELAY_FX
                .iter()
                .position(|c| c.engine == Some(fx.delay_fx))
                .unwrap_or(0),
            delay_filter: fx.delay_filter,
            ping_pong: fx.delay_ping_pong,
            analog: fx.delay_analog,
            delay_fx_variation: fx.delay_fx_variation,
            reverb_on: dec.reverb_enabled,
            rev_sel: REVERB
                .iter()
                .position(|c| c.engine == Some(fx.reverb_model))
                .unwrap_or(tables::REVERB_DEFAULT),
            rev_tone: match fx.reverb_color {
                ReverbColor::Dark => Tone::Dark,
                ReverbColor::Bright => Tone::Bright,
                // CHORALE is the variation flag (`rev_alt`)
                ReverbColor::Normal | ReverbColor::Chorale => Tone::Normal,
            },
            rev_alt: fx.reverb_variation,
            reverb_mix: fx.reverb_mix,
            ..base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_off_unit_keeps_its_stored_knobs_and_an_off_amp_is_neutral() {
        let mut dec = FxDecoded::default();
        dec.reverb_amount = 0.8;
        dec.delay_enabled = true;
        dec.delay_mix = 0.6;
        dec.amp_drive = 7.0;
        let ui = ChainUi::from_decoded(&dec);
        assert!(!ui.reverb_on && (ui.reverb_mix - 0.8).abs() < 1e-6);
        assert!(ui.delay_on && (ui.delay_mix - 0.6).abs() < 1e-6);
        assert!(!ui.amp_on && ui.drive == 0.0);
    }
}
