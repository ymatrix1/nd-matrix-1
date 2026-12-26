//! Preset Library browser over the real presets of the opened backup (manual OS v1.6x p.41-42).
//!
//! The PROGRAM dial walks the occupied locations of the section in order (Num); every step asks
//! the library to load that entry (`LoadRequest::Preset`). Without a backup that holds presets the
//! browser keeps the earlier behaviour (Organ models, `.npno` models, samples): see `list.rs`.

use super::model::PresetKind;

use nord_core::cbin::PresetSection;

impl PresetKind {
    /// The Preset Library section of this browser.
    pub fn section(self) -> PresetSection {
        match self {
            Self::Organ => PresetSection::Organ,
            Self::Piano => PresetSection::Piano,
            Self::Synth => PresetSection::Synth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_preset_kind_names_its_section() {
        assert_eq!(PresetKind::Organ.section(), PresetSection::Organ);
        assert_eq!(PresetKind::Piano.section(), PresetSection::Piano);
        assert_eq!(PresetKind::Synth.section(), PresetSection::Synth);
    }
}
