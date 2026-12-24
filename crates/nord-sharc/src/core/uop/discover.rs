//! On-demand code discovery: translate what runs, never what merely is non-zero.
//!
//! The extent scan of `uop_pass::code_ranges` takes every non-zero parcel of the VISA window for
//! code, so the data tables of a booted image are translated and every store into them counts as
//! `smc`. With discovery on ([`Core::uop_discover`]) the engine is armed with no range: a pc with
//! no block is recorded (the interpreter runs it) and [`Core::uop_maintain`] translates the
//! recorded pcs at the pass boundary. Only executed instructions seed a range, so there is no
//! address limit taken from a firmware image, and code a later program or note reaches for the
//! first time is picked up the same way. Exactness does not depend on the ranges.
use super::run::{CODE_BASE, CODE_SPAN};
use crate::core::Core;

/// Parcels from the first parcel of an instruction to the end of its range: no VISA instruction is
/// longer. VERIFIED: `uop_pass` test `no_instruction_is_longer_than_three_parcels`.
const MAX_PARCELS: u32 = 3;
/// Room for the pcs of one pass before the list grows. ASSUMED: a few thousand distinct pcs run in
/// a first pass; a longer list only reallocates.
const PENDING_CAPACITY: usize = 4096;

/// The pcs seen without a block.
pub(crate) struct Discovery {
    /// One bit per short word of the code window: a pc is recorded once, also when the translator
    /// leaves it to the interpreter and it misses on every pass.
    seen: Vec<u64>,
    pending: Vec<u32>,
}

impl Discovery {
    pub fn new() -> Self {
        Discovery {
            seen: vec![0; CODE_SPAN as usize / 64],
            pending: Vec::with_capacity(PENDING_CAPACITY),
        }
    }

    /// Records that `pc` has no block.
    #[inline]
    pub fn miss(&mut self, pc: u32) {
        let at = pc.wrapping_sub(CODE_BASE);
        if at >= CODE_SPAN {
            return;
        }
        let (word, bit) = (&mut self.seen[at as usize / 64], 1u64 << (at % 64));
        if *word & bit == 0 {
            *word |= bit;
            self.pending.push(pc);
        }
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Forgets which pcs were seen: after blocks were dropped, a pc may need translating again.
    pub fn forget(&mut self) {
        self.seen.fill(0);
    }

    /// Appends the ranges of the pending pcs to `out` and empties the list. Pcs that follow each
    /// other within one instruction share a range; anything further apart did not run and stays
    /// out.
    pub fn take_ranges(&mut self, out: &mut Vec<(u32, u32)>) {
        self.pending.sort_unstable();
        let mut open: Option<(u32, u32)> = None; // (first, last) pc
        let close =
            |(first, last): (u32, u32)| (first, (last + MAX_PARCELS).min(CODE_BASE + CODE_SPAN));
        for &pc in &self.pending {
            open = match open {
                Some((first, last)) if pc - last <= MAX_PARCELS => Some((first, pc)),
                Some(done) => {
                    out.push(close(done));
                    Some((pc, pc))
                }
                None => Some((pc, pc)),
            };
        }
        out.extend(open.map(close));
        self.pending.clear();
    }
}

impl Core {
    /// Turns discovery on for an armed engine (no effect on one that is off). It lasts until the
    /// engine is disarmed or armed again.
    pub fn uop_discover(&mut self) {
        if let Some(hot) = self.uop.as_deref_mut() {
            hot.discovery = Some(Discovery::new());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::support::{core_with, CODE};
    use crate::core::uop::config::UopConfig;

    #[test]
    fn a_pc_is_recorded_once_and_only_inside_the_code_window() {
        let mut d = Discovery::new();
        for pc in [0, CODE_BASE + CODE_SPAN, CODE, CODE] {
            d.miss(pc);
        }
        let mut out = Vec::new();
        d.take_ranges(&mut out);
        assert_eq!(out, vec![(CODE, CODE + 3)]);
        d.miss(CODE);
        assert!(!d.has_pending(), "seen");
        d.forget();
        d.miss(CODE);
        assert!(d.has_pending());
    }

    #[test]
    fn pcs_within_one_instruction_share_a_range_and_further_apart_do_not() {
        let mut d = Discovery::new();
        for pc in [CODE + 20, CODE + 4, CODE + 1, CODE + 8] {
            d.miss(pc);
        }
        let mut out = Vec::new();
        d.take_ranges(&mut out);
        assert_eq!(
            out,
            vec![
                (CODE + 1, CODE + 7),
                (CODE + 8, CODE + 11),
                (CODE + 20, CODE + 23)
            ]
        );
        let end = CODE_BASE + CODE_SPAN;
        d.miss(end - 1);
        out.clear();
        d.take_ranges(&mut out);
        assert_eq!(out, vec![(end - 1, end)], "clamped to the window");
    }

    #[test]
    fn an_engine_armed_with_no_range_translates_what_ran_and_stays_exact() {
        let (mut want, mut got) = (core_with(&[0x0001; 16]), core_with(&[0x0001; 16]));
        got.enable_uop(UopConfig::default(), &[]).unwrap();
        got.uop_discover();
        let start = got.pc;
        assert_eq!((want.run(8), got.run_uop(8)), (None, None));
        assert_eq!(got.uop_stats().translations, 0);
        assert!(got.uop_needs_maintenance(), "eight pcs without a block");
        assert!(got.uop_maintain() > 0);
        assert!(!got.uop_needs_maintenance());
        (want.pc, got.pc) = (start, start);
        assert_eq!((want.run(8), got.run_uop(8)), (None, None));
        assert_eq!(want.state_mismatch(&got), None);
        assert_eq!(got.uop_stats().steps_uop, 8, "{:?}", got.uop_stats());
        assert!(!got.uop_needs_maintenance(), "nothing new ran");
    }

    #[test]
    fn a_disarmed_core_ignores_the_request() {
        let mut c = core_with(&[0x0001]);
        c.uop_discover();
        assert!(!c.uop_enabled() && !c.uop_needs_maintenance());
    }
}
