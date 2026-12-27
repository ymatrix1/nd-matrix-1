//! Command line and report text of `ns4 bench` (the workloads and the timing: [`crate::bench`]).

use crate::bench::{
    block_period, breakdown, run, BenchConfig, BenchReport, Scenario, BLOCK_FRAMES, KEY_RANGE,
    PRD_BLOCK_BUDGET_MS, SAMPLE_RATE,
};
use crate::fx_pool::workers_for;

/// Parses the flags of `ns4 bench`.
pub fn parse(args: &[String]) -> Result<BenchConfig, String> {
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
    };
    let num = |flag: &str, default: usize| -> usize {
        value(flag).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let mut cfg = BenchConfig::default();
    cfg.blocks = num("--blocks", cfg.blocks);
    cfg.warmup_blocks = num("--warmup", cfg.warmup_blocks);
    cfg.multi_out = !args.iter().any(|a| a == "--stereo");
    if args.iter().any(|a| a == "--fx-workers") {
        cfg.fx_workers = match value("--fx-workers").map(String::as_str) {
            Some("auto") => {
                workers_for(std::thread::available_parallelism().map_or(1, |n| n.get()))
            }
            v => v
                .and_then(|v| v.parse().ok())
                .ok_or("--fx-workers needs a number or auto")?,
        };
    }
    cfg.paced = args.iter().any(|a| a == "--paced");
    if args.iter().any(|a| a == "--frames") {
        cfg.frames = value("--frames")
            .and_then(|v| v.parse().ok())
            .filter(|&n| n > 0)
            .ok_or("--frames needs a number of frames above 0")?;
    }
    if let Some(name) = value("--scenario") {
        cfg.scenario = Scenario::parse(name).ok_or_else(|| {
            format!("unknown scenario '{name}' (expected: worst | typical | idle | release | worst-fw-chorus | worst-fw-chorus-var | worst-fw-chorus-exact | worst-fw-spin | organ-leslie)")
        })?;
    }
    Ok(cfg)
}

/// Runs the bench and returns the report text.
pub fn cli(args: &[String]) -> Result<String, String> {
    let cfg = parse(args)?;
    // a fallback run would be reported under the firmware path's name
    let firmware = matches!(
        cfg.scenario,
        Scenario::OrganB3ScanOnly | Scenario::OrganB3Exact
    );
    if firmware && !crate::organ::b3_bass_firmware_status()? {
        return Err("this scenario needs NS4_WAVE_TABLES (the OS update file)".into());
    }
    let mut out = format_report(cfg, &run(cfg));
    if args.iter().any(|a| a == "--breakdown") {
        out.push_str("\nbreakdown (mean ms per block):");
        for (label, ms) in breakdown(cfg) {
            out.push_str(&format!("\n  {ms:8.3}  {label}"));
        }
    }
    Ok(out)
}

/// Human readable report, one metric per line (printed by `ns4 bench`).
pub fn format_report(cfg: BenchConfig, r: &BenchReport) -> String {
    let deadline_ms = block_period(cfg.frames).as_secs_f64() * 1000.0;
    let workload = match cfg.scenario {
        Scenario::Worst => format!(
            "7 layers (Scene II), {} keys held, 7 FX racks + master comp",
            KEY_RANGE.count()
        ),
        Scenario::Idle => "7 layers (Scene II), no key held, 7 FX racks + master comp".to_string(),
        Scenario::Release => {
            "7 layers (Scene II), all keys released, 7 FX racks + master comp".to_string()
        }
        Scenario::Typical => "Scene I (3 layers), 10 keys held, default FX".to_string(),
        Scenario::OrganBassOff => {
            "Scene I (3 layers), 10 keys held, default FX, B3 Bass with the stage off".to_string()
        }
        Scenario::OrganLeslie => {
            "Scene I (3 layers), 10 keys held, default FX, firmware Leslie".to_string()
        }
        Scenario::OrganBass
        | Scenario::OrganBassFast
        | Scenario::OrganFarfisa
        | Scenario::OrganB3
        | Scenario::OrganB3Fast
        | Scenario::OrganB3Vibrato
        | Scenario::OrganB3ScanOnly
        | Scenario::OrganB3Exact => format!(
            "Scene I (3 layers), 10 keys held, default FX, firmware {} stage on Organ A",
            if cfg.scenario == Scenario::OrganBassFast {
                "B3 Bass (fast f64)"
            } else if cfg.scenario == Scenario::OrganBass {
                "B3 Bass"
            } else if cfg.scenario == Scenario::OrganB3 {
                "B3 processor"
            } else if cfg.scenario == Scenario::OrganB3Fast {
                "B3 processor (fast f64)"
            } else if cfg.scenario == Scenario::OrganB3Vibrato {
                "no (default B3, vibrato C3)"
            } else if cfg.scenario == Scenario::OrganB3ScanOnly {
                "B3 scanner only (vibrato C3)"
            } else if cfg.scenario == Scenario::OrganB3Exact {
                "B3 processor and scanner (vibrato C3)"
            } else {
                "Farfisa"
            }
        ),
        Scenario::FwChorus | Scenario::FwChorusVar | Scenario::FwChorusExt40 | Scenario::FwSpin => {
            format!(
                "7 layers (Scene II), {} keys held, 7 FX racks + master comp, firmware Mod 2 {}",
                KEY_RANGE.count(),
                if cfg.scenario == Scenario::FwChorusVar {
                    "CHOR var"
                } else if cfg.scenario == Scenario::FwChorusExt40 {
                    "CHOR var (40 bit)"
                } else if cfg.scenario == Scenario::FwChorus {
                    "CHOR"
                } else {
                    "SPIN"
                }
            )
        }
    };
    format!(
        "ns4 bench: {workload}, {} @ {} Hz, {} frame blocks\n\
         blocks timed        {}\n\
         mean / p50 / p99 / max  {:.3} / {:.3} / {:.3} / {:.3} ms per block (deadline {:.3} ms)\n\
         late blocks         {} of {} ({:.1}%)\n\
         realtime factor     {:.2}x  (CPU load {:.1}% of one core)\n\
         PRD budget          mean <= {PRD_BLOCK_BUDGET_MS} ms: {}\n\
         output hash         {:#018x}  (finite: {}, peak {:.3})",
        if cfg.multi_out { "4 outputs" } else { "stereo" },
        SAMPLE_RATE,
        cfg.frames,
        r.blocks,
        r.mean_ms,
        r.p50_ms,
        r.p99_ms,
        r.max_ms,
        deadline_ms,
        r.late,
        r.blocks,
        r.late as f64 * 100.0 / r.blocks.max(1) as f64,
        r.realtime_factor,
        r.cpu_load() * 100.0,
        if cfg.frames != BLOCK_FRAMES {
            "not applicable (128 frame blocks only)"
        } else if r.mean_ms <= PRD_BLOCK_BUDGET_MS {
            "met"
        } else {
            "NOT met"
        },
        r.hash,
        r.all_finite,
        r.peak,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn flags_parse_and_bad_block_lengths_are_rejected() {
        assert_eq!(parse(&a(&["bench"])).unwrap(), BenchConfig::default());
        let c = parse(&a(&[
            "bench",
            "--frames",
            "32",
            "--fx-workers",
            "3",
            "--paced",
            "--scenario",
            "typical",
        ]))
        .unwrap();
        assert_eq!((c.frames, c.fx_workers, c.paced), (32, 3, true));
        assert_eq!(c.scenario, Scenario::Typical);
        for bad in [["bench", "--frames", "0"], ["bench", "--frames", "x"]] {
            assert!(parse(&a(&bad)).is_err());
        }
        assert!(parse(&a(&["bench", "--scenario", "nope"])).is_err());
        let auto = parse(&a(&["bench", "--fx-workers", "auto"])).unwrap();
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        assert_eq!(auto.fx_workers, workers_for(cores));
        assert!(parse(&a(&["bench", "--fx-workers", "many"])).is_err());
    }

    #[test]
    fn the_report_names_the_block_length_late_blocks_and_budget() {
        let args = a(&[
            "bench",
            "--scenario",
            "typical",
            "--blocks",
            "3",
            "--warmup",
            "1",
        ]);
        let text = cli(&args).unwrap();
        for part in [
            "128 frame blocks",
            "late blocks",
            "of 3 (",
            "realtime factor",
            "PRD budget",
            "10 keys held",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        let mut short = args;
        short.extend(a(&["--frames", "32"]));
        let text = cli(&short).unwrap();
        assert!(
            text.contains("32 frame blocks") && text.contains("not applicable"),
            "{text}"
        );
    }
}
