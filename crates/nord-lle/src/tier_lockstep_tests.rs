//! Whole-core lockstep: where `LleEngine::digest()` only says that two runs differ, a baseline and
//! a tiered engine run side by side and every DSP core is compared with `Core::state_mismatch`
//! (registers, flags, MR, STKY, stacks, interrupt latches) after every tick, which names the field.

use crate::arm::FakeArm;
use crate::engine::LleEngine;
use crate::telemetry::LleTierTelemetry;
use crate::tier_tests::{dsp_engine, patch, TICKS};
use crate::tiers::{EngineTiers, SharcTier};
use nord_sharc::core::Core;

/// `edit(tick, engine)` runs on both engines before each tick; `plan` switches the fast engine.
type Edit<'a> = &'a dyn Fn(u64, &mut LleEngine<FakeArm>);

/// A baseline and a tiered engine side by side: after every tick every DSP core of the tiered
/// engine must equal the baseline's by `Core::state_mismatch` (flags, MR, STKY, float extensions,
/// interrupt latches, stacks, ...; memory is left to `digest()`).
fn lockstep(plan: &[(u64, EngineTiers)], ticks: u64, edit: Edit<'_>) -> Result<(), String> {
    let (mut base, mut fast) = (dsp_engine(ticks), dsp_engine(ticks));
    for t in 0..ticks {
        for (at, tiers) in plan {
            if *at == t {
                fast.set_tiers(*tiers)
                    .map_err(|e| format!("tick {t}: {e}"))?;
            }
        }
        edit(t, &mut base);
        edit(t, &mut fast);
        base.step()?;
        fast.step()?;
        for n in 0..3 {
            let a: &Core = base.bus.nodes_mut()[n].core_mut().unwrap();
            let b: &Core = fast.bus.nodes_mut()[n].core_mut().unwrap();
            if let Some(m) = a.state_mismatch(b) {
                return Err(format!("tick {t} node {n}: {m}"));
            }
        }
    }
    // not vacuous: when the plan asks for a SHARC tier, the uop engine really ran steps (the
    // counters are banked, so this holds after a switch back to the interpreter too)
    if plan.iter().any(|(_, t)| t.sharc != SharcTier::Interp) {
        let share = fast.tier_report().uop_step_share();
        if share <= 0.0 {
            return Err(format!(
                "the plan asked for a uop tier but no uop step ran ({share})"
            ));
        }
    }
    Ok(())
}

fn no_edit(_: u64, _: &mut LleEngine<FakeArm>) {}

#[test]
fn the_program_exercises_flags_and_mr() {
    // the lockstep below only means something if flags, MR and both paths of the conditional
    // jump really vary in the baseline
    let mut e = dsp_engine(TICKS);
    let (mut flags, mut mr, mut steps) = (
        std::collections::BTreeSet::new(),
        false,
        std::collections::BTreeSet::new(),
    );
    let mut last = 0;
    for _ in 0..TICKS {
        e.step().unwrap();
        let c: &Core = e.bus.nodes_mut()[0].core_mut().unwrap();
        flags.insert((c.flags.az, c.flags.an));
        mr |= c.mr != [0, 0];
        if c.steps != last {
            steps.insert(c.steps - last);
            last = c.steps;
        }
    }
    assert!(mr, "the multiplier wrote MR");
    assert!(flags.len() >= 2, "AZ/AN took several values: {flags:?}");
    assert!(
        steps.len() >= 2,
        "the conditional jump went both ways (steps per pass): {steps:?}"
    );
}

#[test]
fn every_tier_combination_stays_in_lockstep_with_the_baseline_core_by_core() {
    for tiers in EngineTiers::all_available() {
        lockstep(&[(0, tiers)], TICKS, &no_edit).unwrap_or_else(|e| panic!("{tiers}: {e}"));
    }
}

#[test]
fn a_switching_walk_and_dsp_code_writes_stay_in_lockstep() {
    let all = EngineTiers::all_available();
    let plan: Vec<(u64, EngineTiers)> = all
        .iter()
        .enumerate()
        .map(|(i, t)| (9 + 23 * i as u64, *t))
        .chain([
            (TICKS - 30, EngineTiers::BASELINE),
            (TICKS - 20, *all.last().unwrap()),
        ])
        .collect();
    let edit = |t: u64, e: &mut LleEngine<FakeArm>| match t {
        70 | 110 => patch(0, [0x0001, 0x0001])(e),
        150 => patch(0, [0x0180, 0x1ecc])(e),
        _ => {}
    };
    lockstep(&plan, TICKS, &edit).unwrap();
}

#[test]
fn a_wrong_flag_or_mr_changes_the_digest_and_the_lockstep_comparison_names_it() {
    let (mut a, mut b) = (dsp_engine(8), dsp_engine(8));
    a.run_ticks(8).unwrap();
    b.run_ticks(8).unwrap();
    let same = a.digest();
    assert_eq!(same, b.digest());
    let c = b.bus.nodes_mut()[0].core_mut().unwrap();
    c.flags.az = !c.flags.az;
    assert_ne!(same, b.digest(), "a wrong AZ");
    let x: &Core = a.bus.nodes_mut()[0].core_mut().unwrap();
    let y: &Core = b.bus.nodes_mut()[0].core_mut().unwrap();
    assert!(x.state_mismatch(y).unwrap().starts_with("flags"));
    let c = b.bus.nodes_mut()[0].core_mut().unwrap();
    c.flags.az = !c.flags.az;
    c.mr[0] += 1;
    assert_ne!(same, b.digest(), "a wrong MR");
    let (x, y): (&Core, &Core) = (
        a.bus.nodes_mut()[0].core_mut().unwrap(),
        b.bus.nodes_mut()[0].core_mut().unwrap(),
    );
    assert!(x.state_mismatch(y).unwrap().starts_with("mr"));
}
