//! The ten Synth pots and their pick-up behaviour (`nord_panel::behaviour::PotTracker`).
//!
//! A pot is a physical object: one position, shared by the three layers. After the focus moves to
//! another layer the stored value differs from the pot position, so the pot ignores input until
//! it crosses or comes near the stored value ([`nord_panel::behaviour::SNAP_TOLERANCE`]).

/// Pots of the Synth section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    OscCtrl,
    OscEnvAmt,
    FilterFreq,
    FilterRes,
    FilterEnvAmt,
    LfoRate,
    LfoModAmt,
    Glide,
    ArpRate,
    ArpRange,
}

impl Knob {
    pub const ALL: [Knob; 10] = [
        Knob::OscCtrl,
        Knob::OscEnvAmt,
        Knob::FilterFreq,
        Knob::FilterRes,
        Knob::FilterEnvAmt,
        Knob::LfoRate,
        Knob::LfoModAmt,
        Knob::Glide,
        Knob::ArpRate,
        Knob::ArpRange,
    ];

    pub(super) fn idx(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_knob_has_its_own_index() {
        for (i, k) in Knob::ALL.iter().enumerate() {
            assert_eq!(k.idx(), i);
        }
    }
}
