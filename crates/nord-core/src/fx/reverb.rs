//! Reverb stage of the per-layer FX chain: the ported firmware routines (D1094).

use super::*;

impl LayerFxChain {
    /// The firmware Spring reverb (`kRvbType` 0 or 1): the routine mixes dry and wet itself from
    /// the `kRvbAmt` words.
    fn process_fw_reverb(&mut self, l: f32, r: f32) -> [f32; 2] {
        let rvb_type = usize::from(self.reverb_variation);
        let ui = fw_map::unit_to_ui(self.reverb_mix.clamp(0.0, 1.0));
        let rv = self
            .fw_reverb
            .get_or_insert_with(|| Box::new(FwReverb::new(rvb_type)));
        if rv.rvb_type() != rvb_type.min(1) {
            rv.set_type(rvb_type);
        }
        let settle = rv.is_fresh();
        rv.set_amount(ui, settle);
        match &mut self.fw_rate_match_rvb {
            Some(rm) => rm.process_frame([l, r], |f| rv.process_frame(f)),
            None => rv.process_frame([l, r]),
        }
    }

    /// Allocates both firmware reverbs once (the multi-tap page tables, about 23 MB, are one
    /// per process), so the first block and a type change only re-initialise them in place
    /// (D480, called by [`LayerFxChain::reserve_firmware_stages`]). Output is unchanged
    /// (`reserved_reverbs_render_like_lazy_ones`).
    pub(super) fn reserve_firmware_reverbs(&mut self) {
        if self.fw_reverb.is_none() {
            self.fw_reverb = Some(Box::new(FwReverb::new(0)));
        }
        if self.fw_reverb_multi.is_none() {
            self.fw_reverb_multi = FwReverbMulti::new(FwReverbMulti::TYPES[0]).map(Box::new);
        }
    }

    /// The `kRvbType` the multi-tap routine runs for a model and its variation flag, or `None`
    /// for a model the port does not cover (Spring has its own routine; type 6 runs on the words
    /// derived from type 7, `docs/research/reverb-leftovers.md`). VERIFIED: the firmware value-name list of `kRvbType` (ARM image
    /// `0xC02CD2BC`, 12 pointers to `Spring, Spring2, Booth, Booth Predelay, Room, Room Predelay,
    /// Stage, Stage Chorale, Hall, Hall Chorale, Cathedral, Cathedral Chorale`) is indexed by the
    /// value, so the model is `type / 2` and the variation flag is `type & 1`
    /// (`docs/research/fx-reverb-names.md`, `tools/fx_reverb_names.py`).
    pub(super) fn fw_multi_type(model: ReverbModel, variation: bool) -> Option<usize> {
        let base = match model {
            ReverbModel::Booth => 2,
            ReverbModel::Room => 4,
            ReverbModel::Stage => 6,
            ReverbModel::Hall => 8,
            ReverbModel::Cathedral => 10,
            ReverbModel::Off | ReverbModel::Spring => return None,
        };
        let t = base + usize::from(variation);
        FwReverbMulti::TYPES.contains(&t).then_some(t)
    }

    /// The `kRvbColor` value of the engine colour: Normal 0, Dark 1, Bright 2. VERIFIED: the
    /// firmware value-name list after the type names is `Normal, Dark, Bright`
    /// (`docs/research/fx-reverb-names.md`). `Chorale` is the engine's name of the type variation
    /// flag (`type & 1`, already part of the `kRvbType`), so it keeps colour 0.
    pub(super) fn fw_multi_color(color: ReverbColor) -> usize {
        match color {
            ReverbColor::Normal | ReverbColor::Chorale => 0,
            ReverbColor::Dark => 1,
            ReverbColor::Bright => 2,
        }
    }

    /// The firmware multi-tap reverb: like [`Self::process_fw_reverb`], the routine mixes dry and
    /// wet itself from the `kRvbAmt` words. A type change retypes the instance in place.
    fn process_fw_reverb_multi(&mut self, rvb_type: usize, l: f32, r: f32) -> [f32; 2] {
        let ui = fw_map::unit_to_ui(self.reverb_mix.clamp(0.0, 1.0));
        match &mut self.fw_reverb_multi {
            Some(rv) => {
                if rv.rvb_type() != rvb_type {
                    rv.set_type(rvb_type);
                }
            }
            None => self.fw_reverb_multi = FwReverbMulti::new(rvb_type).map(Box::new),
        }
        let color = Self::fw_multi_color(self.reverb_color);
        match &mut self.fw_reverb_multi {
            Some(rv) => {
                if rv.color() != color {
                    rv.set_color(color);
                }
                let settle = rv.is_fresh();
                rv.set_amount(ui, settle);
                match &mut self.fw_rate_match_rvb {
                    Some(rm) => rm.process_frame([l, r], |f| rv.process_frame(f)),
                    None => rv.process_frame([l, r]),
                }
            }
            None => [l, r],
        }
    }

    pub(super) fn process_reverb(&mut self, l: f32, r: f32) -> [f32; 2] {
        if self.reverb_model == ReverbModel::Off || self.reverb_mix <= 0.0 {
            return [l, r];
        }
        match Self::fw_multi_type(self.reverb_model, self.reverb_variation) {
            Some(t) => self.process_fw_reverb_multi(t, l, r),
            // `fw_multi_type` covers every other model (test `every_model_has_a_firmware_routine`).
            None => self.process_fw_reverb(l, r),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverb_tail_is_finite_after_an_impulse() {
        let mut fx = LayerFxChain::new(48_000.0);
        let mut peak = 0.0f32;
        for n in 0..4096 {
            let x = if n == 0 { 1.0 } else { 0.0 };
            let [l, r] = fx.process_reverb(x, x);
            assert!(l.is_finite() && r.is_finite());
            peak = peak.max(l.abs()).max(r.abs());
        }
        assert!(peak <= 4.0);
    }

    #[test]
    fn every_model_has_a_firmware_routine() {
        for model in [
            ReverbModel::Booth,
            ReverbModel::Room,
            ReverbModel::Stage,
            ReverbModel::Hall,
            ReverbModel::Cathedral,
        ] {
            for variation in [false, true] {
                assert!(LayerFxChain::fw_multi_type(model, variation).is_some());
            }
        }
        assert!(LayerFxChain::fw_multi_type(ReverbModel::Spring, false).is_none());
    }
}
