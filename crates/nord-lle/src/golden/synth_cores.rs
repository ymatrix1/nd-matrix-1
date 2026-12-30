//! Opt-in (`lle_golden --synth-cores`): a scenario with the three synth voice cores loaded.
//!
//! Under the firmware routing the SY frame goes only to these cores (D1106,
//! [`crate::fw_route::sy`]), so a scenario that leaves one out drops the voices it would play:
//! `sy-key` is silent at the host and `pno-key` loses the voices of ORG core 1 and 2
//! (`docs/research/lle-census-synth-cores.md`). The pinned scenarios do not change.

use super::scenario::Scenario;
use crate::fw_route::sy::CONSUMERS;

impl Scenario {
    /// This scenario with every synth core it lacks added. A scenario with an empty chip list
    /// already loads every chip. The slice is leaked, as in [`Scenario::with_notes`].
    pub fn with_synth_cores(&self) -> Scenario {
        if self.chips.is_empty() {
            return *self;
        }
        let mut chips = self.chips.to_vec();
        chips.extend(
            CONSUMERS
                .iter()
                .map(|c| c.0)
                .filter(|n| !self.chips.contains(n)),
        );
        Scenario {
            chips: Box::leak(chips.into_boxed_slice()),
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fw_route::sy::CONSUMERS;
    use crate::golden::scenario::{find, SCENARIOS};

    #[test]
    fn every_scenario_gets_each_synth_core_once() {
        for s in &SCENARIOS {
            let w = s.with_synth_cores();
            for (core, _, _) in CONSUMERS {
                assert!(w.loads(core), "{}: {core}", s.name);
            }
            for chip in s.chips {
                assert!(w.loads(chip), "{}: {chip} kept", s.name);
            }
            let mut names = w.chips.to_vec();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), w.chips.len(), "{}", s.name);
        }
        // the pinned sample scenario has none of them
        let sy = find("sy-key").unwrap();
        assert!(CONSUMERS.iter().all(|c| !sy.loads(c.0)));
        assert!(find("idle").unwrap().with_synth_cores().chips.is_empty());
    }
}
