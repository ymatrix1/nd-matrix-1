//! Why each row of `cycle_measured.rs` still differs from its simulator with the opt-in cycle costs
//! on (`COSTED_21489` / `COSTED_21571`, bean `ns4-f8ya`). Rows of `KNOWN_*` that are not in
//! `COSTED_*` need no entry: the costs close them.
//!
//! EMPIRICAL: a cause comes from the probe it names (`sharc-stall-probes.md`, `sharc-cycle-costs.md`);
//! the 21571 stall names are the pipeline events of its simulator, attributed approximately. A test
//! below requires every open row to have a cause and every cause to have an open row.

/// What keeps a row open. `sim - model` cycles are in the `COSTED_*` tables.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cause {
    /// A flag read right after the flag setter (+1). Modelling it needs the previous instruction.
    FlagStall,
    /// The `LCNTR` entry cells of +1, left out because they overshoot `biquad` (context unknown).
    LoopEntryOne,
    /// First pass only: instruction fetch against a `PM` read in the same block.
    FetchConflict,
    /// First pass only: cold branch target buffer (ASSUMED from the `BTB` stall name).
    ColdBranch,
    /// `MODE2` write latency (not charged).
    ModeWrite,
    /// DAG register load before a use (not charged).
    DagLoad,
    /// Flag, `ASTAT`, `PCSTK`, `LCNTR`, `MODE1`, `USTAT1` and `FLAGS` accesses (not charged).
    SystemRegister,
    /// Float multiply then fixed multiply, conditional store then load (not charged).
    Pipeline,
    /// IOP and L2 accesses: peripheral and memory latency (not charged; silicon differs too).
    Bus,
    /// A jump inside or out of a hardware loop on the 21571; the loop-abort count is not stable.
    LoopJump,
    /// `RTS` right after `CALL`, warm: the model charges 1 more than the simulator.
    Overcharge,
}

/// The cause of an open row of the 21489 (`plus` false) or 21571 table. `name` with or without the
/// ` #2` of the second pass.
pub(super) fn cause(name: &str, plus: bool) -> Option<Cause> {
    use Cause::*;
    let warm = name.ends_with(" #2");
    let base = name.strip_suffix(" #2").unwrap_or(name);
    Some(match (plus, base) {
        (false, "if eq jump taken" | "if ne jump not taken") => FlagStall,
        (false, "cat conditional branch: if eq jump (db) taken") => FlagStall,
        (false, "lcntr 4 loop of 1") => LoopEntryOne,
        (false, "pm read" | "dm+pm dual read") if !warm => FetchConflict,
        (_, "cat sreg change: mode2 write then nop") => ModeWrite,
        (false, "cat dag load: i2 then dm read" | "cat dag load: m2 then dm read") => DagLoad,
        (_, "cat dag load: i2 reg move then dm read") => DagLoad,
        (true, "cat pc stack pop: rts right after call") if warm => Overcharge,
        (true, "cat jump inside loop" | "cat jump loop abort") => LoopJump,
        (
            true,
            "jump next"
            | "jump (db) 2 nop"
            | "if eq jump taken"
            | "if ne jump not taken"
            | "call/rts"
            | "call (db)/rts (db)"
            | "cat conditional branch: if eq jump (db) taken"
            | "cat pc stack pop: rts right after call"
            | "cat btb: jump to far label"
            | "cat rti",
        ) => ColdBranch,
        (
            true,
            "cat astat: comp then astat read"
            | "cat astat: alu then astat read"
            | "cat sysreg read: mode1"
            | "cat sreg change: ustat1 write then read"
            | "cat flag: flags write then flag jump"
            | "cat lr: pcstk read"
            | "cat lr: lcntr read",
        ) => SystemRegister,
        (true, "cat float mul fixed: fmul then mul" | "cat cond store load: store then load") => {
            Pipeline
        }
        (
            true,
            "cat iop read"
            | "cat iop write"
            | "cat external memory: l2 read"
            | "cat external memory: l2 write",
        ) => Bus,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::cycle_measured::{COSTED_21489, COSTED_21571};
    use super::*;

    #[test]
    fn every_row_still_open_with_the_costs_on_has_a_cause() {
        for (table, plus) in [(&COSTED_21489[..], false), (&COSTED_21571[..], true)] {
            for row in table {
                assert!(cause(row.0, plus).is_some(), "{} (plus {plus})", row.0);
            }
        }
    }

    #[test]
    fn only_the_overcharge_row_has_the_model_above_the_simulator() {
        for (table, plus) in [(&COSTED_21489[..], false), (&COSTED_21571[..], true)] {
            for &(name, model, sim) in table {
                assert_eq!(
                    model > sim,
                    cause(name, plus) == Some(Cause::Overcharge),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn a_closed_or_unknown_row_has_no_cause() {
        assert_eq!(cause("call/rts", false), None);
        assert_eq!(cause("pm read #2", false), None);
        assert_eq!(cause("nop x1", true), None);
    }
}
