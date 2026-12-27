//! Percussion buttons of Organ B (manual p.20); Organ A's are the `organ_perc_*` parameters.
//!
//! IDs are additive: `organ_b_perc_{enable,soft,fast,third}`. Defaults equal `OrganLayer::new`,
//! so a fresh instance renders as before.

use crate::program_hold::Gate;
use nih_plug::prelude::*;
use nord_core::organ::OrganLayer;

#[derive(Params)]
pub struct OrganBPercParams {
    #[id = "organ_b_perc_enable"]
    pub enable: BoolParam,
    #[id = "organ_b_perc_soft"]
    pub soft: BoolParam,
    #[id = "organ_b_perc_fast"]
    pub fast: BoolParam,
    #[id = "organ_b_perc_third"]
    pub third: BoolParam,
}

impl Default for OrganBPercParams {
    fn default() -> Self {
        Self {
            enable: BoolParam::new("Organ B Percussion", true),
            soft: BoolParam::new("Organ B Percussion Soft", false),
            fast: BoolParam::new("Organ B Percussion Fast", true),
            third: BoolParam::new("Organ B Percussion Third", false),
        }
    }
}

impl OrganBPercParams {
    /// Copies what `g` lets the host drive into Organ B (no allocation; audio-thread safe).
    pub(crate) fn sync_gated(&self, organ_b: &mut OrganLayer, g: Gate) {
        g.with(&self.enable, |v| organ_b.percussion_enabled = v);
        g.with(&self.soft, |v| organ_b.percussion_soft = v);
        g.with(&self.fast, |v| organ_b.percussion_fast_decay = v);
        g.with(&self.third, |v| organ_b.percussion_third_harmonic = v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_core::engine::Stage4Engine;

    fn flags(o: &OrganLayer) -> [bool; 4] {
        [
            o.percussion_enabled,
            o.percussion_soft,
            o.percussion_fast_decay,
            o.percussion_third_harmonic,
        ]
    }

    #[test]
    fn defaults_leave_the_engine_unchanged() {
        let mut engine = Stage4Engine::new(44_100.0);
        let before = flags(&engine.organ_b);
        OrganBPercParams::default().sync_gated(&mut engine.organ_b, Gate::OPEN);
        assert_eq!(flags(&engine.organ_b), before);
    }

    #[test]
    fn every_button_reaches_organ_b() {
        let params = OrganBPercParams {
            enable: BoolParam::new("e", false),
            soft: BoolParam::new("s", true),
            fast: BoolParam::new("f", false),
            third: BoolParam::new("t", true),
        };
        let mut engine = Stage4Engine::new(44_100.0);
        params.sync_gated(&mut engine.organ_b, Gate::OPEN);
        assert_eq!(flags(&engine.organ_b), [false, true, false, true]);
    }
}
