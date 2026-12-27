//! Layer L3: lockstep of the tiered machine against the interpreter, with bisection to one
//! instruction (design note 8, `docs/specs/arm0-superblocks.md` gate G1).
//!
//! Before each chunk the `Machine` is cloned, the reference (`predecode = false`, tiers off)
//! runs the same chunk on the clone, and the two [`snapshot`]s are compared: registers, flags,
//! masks, mode, `insns`, the fault, the memory hash, device counters, messages, auto mapped
//! pages, the tick clock and the board models. On a mismatch [`bisect`] finds the shortest run
//! from the saved state that differs and names the differing field.

use super::config::SbConfig;
use super::run::run_sb_full;
use super::testkit::snapshot;
use super::SbState;
use crate::machine::{Machine, Stop};

/// The first observable difference between the tiered run and the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Divergence {
    /// `cpu.insns` at the end of the divergent instruction (or chunk).
    pub at_insn: u64,
    pub pc: u32,
    /// Readable description of the differing field.
    pub field: String,
}

fn fresh(cfg: &SbConfig) -> SbState {
    SbState {
        cfg: cfg.clone(),
        ..SbState::default()
    }
}

/// `None` when `tiered` (which stopped with `a`) and `reference` (`b`) are observably equal.
fn differs(tiered: &Machine, a: Stop, reference: &Machine, b: Stop) -> Option<String> {
    if a != b {
        return Some(format!("stop: {a:?} != {b:?}"));
    }
    snapshot(tiered, None).diff(&snapshot(reference, None))
}

/// Run both tiers for `n` instructions from `before`.
fn pair(before: &Machine, sb: &mut SbState, n: u64, until: u32, stop: Option<u32>) -> Run {
    let mut tiered = before.clone();
    let a = run_sb_full(&mut tiered, sb, n, until, stop).1;
    let mut reference = before.clone();
    reference.predecode = false;
    let b = reference.run(n, until, stop).1;
    Run {
        diff: differs(&tiered, a, &reference, b),
        tiered,
        stop: a,
    }
}

struct Run {
    tiered: Machine,
    stop: Stop,
    diff: Option<String>,
}

/// Run up to `total` instructions in lockstep chunks of `chunk`, until a chunk ends in a stop
/// other than the budget. `m` and `sb` advance as the tiered run does. `Ok((instructions
/// compared, the last stop))` when nothing differed.
pub(crate) fn lockstep(
    m: &mut Machine,
    sb: &mut SbState,
    chunk: u64,
    total: u64,
    until: u32,
    stop: Option<u32>,
) -> Result<(u64, Stop), Divergence> {
    let start = m.cpu.insns;
    let mut last = Stop::Budget;
    while m.cpu.insns - start < total {
        let n = chunk.min(total - (m.cpu.insns - start)).max(1);
        let before = m.clone();
        let run = pair(&before, sb, n, until, stop);
        if let Some(field) = run.diff {
            // a difference a cold cache does not show depends on the warm traces: report the
            // chunk as it is
            return Err(
                bisect(&before, &sb.cfg, n, until, stop).unwrap_or(Divergence {
                    at_insn: run.tiered.cpu.insns,
                    pc: run.tiered.cpu.r[15],
                    field: format!("warm cache only: {field}"),
                }),
            );
        }
        *m = run.tiered;
        last = run.stop;
        if last != Stop::Budget {
            break;
        }
    }
    Ok((m.cpu.insns - start, last))
}

/// The shortest run of at most `chunk` instructions from `before`, with a cold tier state, that
/// differs from the reference; `None` when the whole chunk agrees. Binary search: a divergence
/// that a later instruction repairs can make it report a longer run than the shortest one.
pub(crate) fn bisect(
    before: &Machine,
    cfg: &SbConfig,
    chunk: u64,
    until: u32,
    stop: Option<u32>,
) -> Option<Divergence> {
    let at = |n: u64| pair(before, &mut fresh(cfg), n, until, stop);
    at(chunk).diff.as_ref()?;
    let (mut lo, mut hi) = (1u64, chunk);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if at(mid).diff.is_some() {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    let run = at(lo);
    Some(Divergence {
        at_insn: run.tiered.cpu.insns,
        pc: run.tiered.bus.pc,
        field: run.diff?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::sb::mutants::{self, MUTANTS};
    use crate::machine::sb::testgen::{machine_with, tiny_loop};

    #[test]
    fn a_loop_runs_in_lockstep_over_many_chunks() {
        let mut m = machine_with(&tiny_loop(), 3, true);
        let mut sb = fresh(&SbConfig::on());
        assert_eq!(
            lockstep(&mut m, &mut sb, 37, 2_000, 0, None),
            Ok((2_000, Stop::Budget))
        );
        assert_eq!(bisect(&m, &sb.cfg, 100, 0, None), None);
    }

    /// The lockstep must see a wrong tier: some registered executor mutant makes it report a
    /// divergence on the loop, with the instruction it happens at.
    #[test]
    fn a_wrong_executor_is_reported_with_the_instruction() {
        let seen = MUTANTS.iter().find_map(|&(id, _)| {
            mutants::with(id, || {
                std::panic::catch_unwind(|| {
                    let mut m = machine_with(&tiny_loop(), 3, true);
                    lockstep(&mut m, &mut fresh(&SbConfig::on()), 64, 512, 0, None).err()
                })
                .ok()
                .flatten()
            })
        });
        let d = seen.expect("at least one mutant changes the loop");
        assert!(d.at_insn > 0 && !d.field.is_empty(), "{d:?}");
    }
}
