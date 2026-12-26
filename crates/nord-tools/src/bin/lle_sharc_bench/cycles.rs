//! `--cycle-costs` (bean `ns4-f8ya`): switches the opt-in SHARC cycle costs on for every core and
//! prints what they add to the core clock of a pass.
use nord_sharc::runner::pass_sched::PassJob;

/// Sets [`nord_sharc::core::Core::cycle_costs`] on every job and returns each core's
/// `(steps, cycles)` before the run.
pub fn arm(jobs: &mut [PassJob], costs: bool) -> Vec<(u64, u64)> {
    jobs.iter_mut()
        .map(|j| {
            j.core.cycle_costs = costs;
            (j.core.steps, j.core.cycles())
        })
        .collect()
}

/// One line per core: instructions and core-clock cycles per pass over all `passes` (warm-up
/// included). The difference is the stall cycles: interrupt stalls plus, when on, the cycle costs.
pub fn text(jobs: &[PassJob], before: &[(u64, u64)], passes: u32) -> String {
    let n = f64::from(passes.max(1));
    jobs.iter()
        .zip(before)
        .map(|(j, &(steps0, cycles0))| {
            let steps = (j.core.steps - steps0) as f64 / n;
            let cycles = (j.core.cycles() - cycles0) as f64 / n;
            let extra = if steps > 0.0 {
                (cycles / steps - 1.0) * 100.0
            } else {
                0.0
            };
            format!(
                "{} | costs={} instructions/pass={steps:.1} cycles/pass={cycles:.1} (+{extra:.2} %)\n",
                j.name, j.core.cycle_costs
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_sharc::runner::live_presets::boot_core;
    use nord_sharc::runner::pass_sched::{run_ticks, Engine};
    use nord_sharc::runner::periph_run::PeriphOpts;
    use nord_sharc::runner::uop_report::measure::{synthetic_image, synthetic_preset};

    fn jobs() -> Vec<PassJob> {
        let preset = synthetic_preset();
        let core = boot_core(&synthetic_image(), &preset, &PeriphOpts::default()).unwrap();
        vec![PassJob::from_preset(
            "A",
            core,
            &preset,
            Vec::new(),
            Engine::Interp,
        )]
    }

    #[test]
    fn the_costs_are_set_on_every_job_and_the_line_reports_the_clock() {
        let mut j = jobs();
        let before = arm(&mut j, true);
        assert!(j[0].core.cycle_costs);
        let r = run_ticks(j, 1, 3).unwrap();
        let line = text(&r.jobs, &before, 4);
        assert!(
            line.starts_with("A | costs=true instructions/pass="),
            "{line}"
        );
        let mut off = jobs();
        arm(&mut off, false);
        assert!(!off[0].core.cycle_costs);
    }

    #[test]
    fn a_run_without_passes_divides_by_one() {
        let mut j = jobs();
        let before = arm(&mut j, false);
        assert!(text(&j, &before, 0).contains("instructions/pass=0.0 cycles/pass=0.0 (+0.00 %)"));
    }
}
