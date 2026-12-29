//! `lle_engine_run`: renders a short deterministic stretch with the unified LLE engine (ARM0 +
//! the DSP images, bean `ns4-lle5`, `docs/specs/lle-engine.md`) from local-only images and reports
//! what ran, wall time per subsystem and whether two runs are hash-identical. Offline, one thread,
//! slower than real time; it makes no claim about audio quality.
//!
//! ```text
//! lle_engine_run --dir DIR [--ticks N] [--runs N] [--note-on TICK:NOTE:VEL]... [--note-off TICK:NOTE]...
//!                [--npno FILE] [--no-arm] [--wav OUT] [--dump-msgs DIR]
//!                [--arm-tier baseline|sb|sb-native] [--sharc-tier interp|uop|uop-native]
//!                [--warmup N] [--telemetry FILE] [--check-baseline] [--dsp-threads N]
//!                [--tick-budget legacy|hardware|N] [--delivery] [--input-mode instant|paced] [--keybed]
//!                [--cc TICK:CONTROLLER:VALUE]... [--bend TICK:VALUE]... [--pc TICK:PROGRAM]... [--boot-log FILE] [--volume 0..127]
//!                [--library FILE.npno [--library-entry N]] [--library-bind-after TICK] [--library-layer A|B]
//!                [--library-second FILE.npno [--library-entry-second N] [--library-layer-second A|B]]
//!                [--no-dsp-ready] [--trace-smp-voice] [--irq-tick-step N] [--trace-sy-store ADDR:LEN] [--sy-service-feed] [--boot-gpio-ready] [--boot-budget N]
//!                [--sample FILE.nsmp4 [--sy-pcm-feed] [--sample-layer a|b|c=FILE]... [--sample-bind-after TICK]]
//!                [--dsp-message TICK:PATH:COMM:WORD:VALUE]... [--flow-comm]
//!                [--fx-reverb off|0..=11] [--fx-routing assumed|firmware] [--smp-bus-tap] [--fx-to-rotary] [--legacy-sy-two-isrs]
//!   --fx-routing  `firmware` (D482, D1106) wires the tone chips to the FX cores as the images'
//!            SPORT DMA descriptors do. It is the default when the images carry every chip of that
//!            plan and no option needs the assumed routes (`--smp-bus-tap`, `--fx-to-rotary`,
//!            `--synth-tap`, `--no-arm`); `assumed` opts out
//!   --legacy-sy-two-isrs  the SY runs two interrupts per pass without the voice cores' pitch link,
//!            as before D1213 (also `NS4_LLE_LEGACY_SY_TWO_ISRS=1`). By default it runs one, and
//!            with the three synth voice cores loaded they write its pitch table
//!            (`docs/research/sy-pitch-sport3.md`)
//!   --fx-reverb  opt-in (D455): serve the FX pool sizes and run the stage pumps; a type also
//!            selects that program reverb (v1.66 images; `off` is the dry reference)
//!   --fx-to-rotary opt-in: the FX cores' To Rotary bus runs through the Leslie on PNO core 1 and
//!                back (`nord_lle::rotary_loop`); needs PNO, `--fx-reverb` and the assumed routing
//!   The sample DSP's IIR accelerator (the piano rocker filters) runs by default, so the piano
//!            reaches the SMP ring through the post stage as the firmware leaves it, gates closed
//!            (`docs/research/smp-gate-job.md`); `NS4_LLE_IIR_ACCEL=0` opts out
//!   --smp-bus-tap  opt-in: the piano chip is read at its layer bus (unity stand-in, ASSUMED level);
//!            needs the assumed routing
//!   --flow-comm  after the boot, count the calls of the DSP link flow control routine by the comm
//!            object passed, next to the routed messages per comm (run without --boot-log, so that
//!            every routed message came from this ARM)
//!   --bend   MIDI pitch bend at TICK, 14 bit (0..=16383, centre 8192)
//!   DIR      image directory, layout in `nord_lle::load` (arm/, PNO/, ORG/, SY/, SMP/, FX/)
//!   --ticks  ARM timer ticks to run after the boot (24,000 = 1 s of virtual time), default 2400
//!   --runs   how many times to run the whole thing for the determinism check (default 2)
//!   --no-arm DSP chips only, scripted events are dropped (no firmware needed)
//!   --arm-tier / --sharc-tier  the execution tiers (default baseline / interp = today's behaviour,
//!            same digest in every combination; the native tiers need
//!            `--features nord-lle/sb-native` / `nord-lle/uop-native`, else the run is refused)
//!   --dsp-threads  host threads of the DSP passes (default 1); passes of one tick that no hook ties
//!            together run side by side, same digest; --check-baseline compares against 1 thread
//!   --warmup  ticks excluded from the timing percentiles (counters and state are not reset)
//!   --telemetry  writes the tier report (ARM tick and SHARC pass p50/p99/max, uop step split) as JSON
//!   --input-mode  `instant` (default, today's behaviour) queues each MIDI message at once; `paced`
//!            delivers one byte per 7.68 ticks (`docs/research/keybed-link.md`)
//!   --keybed  channel 1 notes are struck on the keybed the firmware's PRU1 scans, not sent as
//!            MIDI (`docs/research/keybed-pru1.md`); not with `--input-mode paced`
//!   --check-baseline  one more run on the baseline tiers; digest and host buffer must be identical
//!   --tick-budget  ARM instructions per 24 kHz tick: legacy (200,000, default), hardware (19,000,
//!            456 MHz / 24 kHz at CPI 1) or a count (`nord_lle::tick_budget`, D268)
//!   --delivery  keeps the message log and prints the pass-and-order and content digests and the
//!            delivery passes (the log grows with the run, so it is off by default)
//!   --library-layer-second  layer of the second entry (default: that of the first)
//!   --library-second  loads a second entry through `select(core, id, 1)`; --no-dsp-ready omits the
//!            harness's ASSUMED GPIO/status ready hooks; --trace-smp-voice watches the SMP voice
//!            records (`smp_trace.rs`, OQ50)
//!   --irq-tick-step N  opt-in (default 0 = frozen): the tick word counts N per read inside an injected
//!            ARM interrupt, so waits on it end (`Machine::irq_tick_step`; a Sample note on with the
//!            served library hangs the timer handler without it, `lle-flash-reads.md` s3b)
//!   --sy-service-feed  opt-in (default off): keep feeding the SY ring while its interrupt waits in the
//!            ARM claimed flash service loop (`sy_service_feed.rs`)
//!   --boot-gpio-ready  opt-in: the ASSUMED GPIO ready hook during the ARM boot, so that with
//!            `NS4_LLE_FLASH_IMAGE` the sample manager scans the library as in `library_flash_boot`
//!   --boot-budget N  instruction budget of the ARM boot (default 1.5 G; the library scan needs ~6.1 G)
//!   --trace-sy-store ADDR:LEN  opt-in store watch of SY data memory (ADDR decimal or 0x hex, LEN decimal):
//!            writes by core pc, DMA or host alike, window before/after (`sy_trace.rs`)
//!   --trace-sy-store-rows FILE  also writes every recorded store: core step, pc, address, value
//!   --rwatch NODE:ADDR:LEN  lists the instructions of one core that load from the window
//!            (`rwatch.rs`); one window per node
//!   --wwatch NODE:ADDR:LEN  the same for the instructions that store into the window
//!   --probe NODE:ADDR:COUNT  samples a DM window of one DSP core after every tick and reports
//!            its peak (float) and first non-zero tick; repeatable (`dm_probe.rs`)
//!   --synth-tap  opt-in stand-in for the mix the ARM stream never installs: the synth voice channel
//!            records `DM(0xC1F89 + 0x36 c)` of pno2 and org2 are added to their output frames
//!            (`audio_bus_voice.rs`)
//!   --master-clock  opt-in: copies PNO core 1's Master Clock position `DM(0xB0164..)` into the ARM's
//!            SPI return after every tick, so a layer arpeggiator with Master Clock sync steps
//!            (`nord_lle::return_feed`, `docs/research/lle-synth-voice-path.md`)
//! --live-return  words the ARM reads and never wrote come from the DSP cores (`nord_lle::live_return`);
//! the default with a booted ARM, `NS4_LLE_LIVE_RETURN=0` opts out
//! --sy-voice-free  voices the SY DSP reports idle again read idle to the ARM (`nord_lle::sy_voice_free`)
//!   --arm-count ADDR  counts calls of the ARM function at ADDR (`Hook::Count`, behaviour unchanged)
//!   --return-log N  prints the first N DSP-to-ARM SPI reads by (chip, address, caller): a summary
//!   --arm-peek ADDR[>OFF...][:COUNT]  prints ARM words after the run (pointer chain, `arm_peek.rs`)
//!   --boot-log / --volume  replay the recorded boot DSP stream and inject a master volume
//!            event (`boot.rs`); without them every program renders digital silence
//!   --keep-boot-ports  opt-in (`NS4_LLE_BOOT_PORTS=1|true|yes`): capture real EMIFA DSP port
//!            writes during `Arm0` boot recall without `--boot-log` (cannot combine with `--boot-log`)
//!   --sample  binds one `.nsmp4` to every SAMPLE layer (A, B, C) of the recalled program
//!            (`sample.rs`, the golden `sy-key` stand-in)
//!   Without --sample, a program with SAMPLE layers takes their files from the user's sound
//!            library (`NS4_LIBRARY`, `ns4 library set`), by the sample ids the booted ARM holds.
//!   The SY reads the files from its flash through its external-port chain and unpacks them
//!            itself (`docs/research/sy-chain-sample-file.md`)
//!   --sy-pcm-feed  opt-out: the decoded stroke of each voice goes straight into its ring
//!   --sample-layer  with --sample, the `.nsmp4` of one synth layer, repeatable
//!   --sample-sty  with --sample, also sends the sample's `sty` DSP tables to ORG and PNO
//!   a fault in any run exits non-zero; data bytes (note, velocity) must be 0..=127
//! ```
use args::{parse, Args};
use nord_core::lle_io::{link, LleInput};
use nord_lle::arm::{Arm0, ArmHost, FakeArm};
use nord_lle::engine::{LleEngine, Precision};
use nord_lle::keybed::{InputMode, PacedHost};
use nord_lle::load::{build_chips, default_routes, read_dir};
use nord_lle::sample_bind_at::BindAtArm;
use nord_lle::scheduled::ScheduledMessagesArm;
use nord_lle::telemetry::LleTierTelemetry;
use nord_lle::tier_chips::build_tiered_chips;
use nord_lle::tiers::{EngineTiers, SharcTier};
use nord_sharc::audio_clock::FRAME_RATE_HZ;
use nord_sharc::runner::audio::wav_bytes;
use report::{level, ms, stage, write_msgs};
use std::fmt::Write as _;
use std::time::Instant;

#[path = "lle_engine_run/args.rs"]
mod args;
#[path = "lle_engine_run/arm_peek.rs"]
mod arm_peek;
#[path = "lle_engine_run/boot.rs"]
mod boot;
#[path = "lle_engine_run/digests.rs"]
mod digests;
#[path = "lle_engine_run/dm_probe.rs"]
mod dm_probe;
#[path = "lle_engine_run/report.rs"]
mod report;
#[path = "lle_engine_run/routing.rs"]
mod routing;
#[path = "lle_engine_run/rwatch.rs"]
mod rwatch;
#[path = "lle_engine_run/sample.rs"]
mod sample;
#[path = "lle_engine_run/smp_trace.rs"]
mod smp_trace;
#[path = "lle_engine_run/sy_trace.rs"]
mod sy_trace;
#[path = "lle_engine_run/tiers.rs"]
mod tiers;

struct Outcome {
    fault: Option<String>,
    digest: u64,
    report: String,
    left: Vec<f32>,
    right: Vec<f32>,
    /// What really ran on a fast tier (the check against the baseline says it).
    ran: tiers::Ran,
}

/// Whether the run gets the PRU0 delay path (`NS4_LLE_PRU_DELAY`, value `env`). The PRU runs once
/// per tone pass, so the FX cores must too: firmware routing at the firmware pass rate. There it is
/// on by default when the run `can` feed it (a booted ARM and both FX cores); `0` opts out. By
/// name it is refused without the routing and rate.
fn pru_wanted(
    env: Option<&str>,
    rate: Option<&str>,
    fw_routing: bool,
    can: bool,
) -> Result<bool, String> {
    let paced = fw_routing && nord_lle::fw_route::rate::enabled(rate);
    if !nord_lle::pru::enabled(env) {
        return Ok(false);
    }
    if env.is_none() {
        return Ok(paced && can);
    }
    if !paced {
        return Err(format!(
            "{} needs --fx-routing firmware at the firmware FX pass rate",
            nord_lle::pru::ENV
        ));
    }
    Ok(true)
}

/// Whether the run gets the FX chip's FIR0: by default when both FX cores are loaded
/// (`NS4_LLE_FX_FIR=0` opts out), and on request by name, which then needs both.
fn fx_fir_wanted(env: Option<&str>, names: &[String]) -> bool {
    let both = ["fx1", "fx2"].iter().all(|n| names.iter().any(|x| x == n));
    nord_lle::fx_fir::enabled(env) && (env.is_some() || both)
}

/// Turns the live return layer on when asked (`--live-return`) or by default, and says which.
/// A default that cannot apply (no booted ARM, an OS without a known read routine) is skipped
/// with a line; the same on an explicit flag is an error. Returns whether it is on.
fn apply_live_return<A: nord_lle::arm::ArmHost>(
    e: &mut LleEngine<A>,
    asked: bool,
    env: Option<&str>,
    out: &mut String,
) -> Result<bool, String> {
    if !asked && !nord_lle::live_return::enabled(env) {
        return Ok(false);
    }
    match e.set_live_return() {
        Ok(()) => {
            let _ = writeln!(out, "live DSP return ({})", nord_lle::live_return::ENV);
            Ok(true)
        }
        Err(err) if asked => Err(err),
        Err(err) => {
            let _ = writeln!(out, "live DSP return off: {err}");
            Ok(false)
        }
    }
}

fn run_once(a: &Args, tiers: EngineTiers, threads: usize, first: bool) -> Result<Outcome, String> {
    let tiers = a.tier.applied(tiers, a.no_arm);
    let mut out = String::new();
    let t = Instant::now();
    let images = read_dir(&a.dir)?;
    let _ = writeln!(
        out,
        "images read in {:.2}s; missing: {}",
        t.elapsed().as_secs_f64(),
        images.missing.len()
    );
    for m in &images.missing {
        let _ = writeln!(out, "  missing {m}");
    }
    let t = Instant::now();
    // tier-capable chips only when a SHARC tier or the timing is asked for: the default run
    // builds exactly the chips it always did
    let mut bound = a.sample.read()?;
    let (mut chips, handles) = if tiers.sharc != SharcTier::Interp || a.tier.telemetry.is_some() {
        let t = build_tiered_chips(&images, tiers.sharc)?;
        (t.chips, Some(t.handles))
    } else {
        (build_chips(&images)?, None)
    };
    let names: Vec<String> = chips.iter().map(|c| c.name.clone()).collect();
    let _ = writeln!(
        out,
        "DSP booted in {:.2}s: {names:?}",
        t.elapsed().as_secs_f64()
    );
    let asked = routing::Asked {
        firmware: a.fx_routing,
        assumed_only: a.no_arm || a.smp_bus_tap || a.to_rotary || a.synth_tap,
    };
    let (fw_plan, note) = routing::choose(asked, &names, || {
        nord_lle::fw_route::plan_for(&a.dir, &images)
    })?;
    if let Some(note) = note {
        let _ = writeln!(out, "{note}");
    }
    let fw_routing = fw_plan.is_some();
    let (routes, fw_plan) = if let Some(plan) = fw_plan {
        (nord_lle::fw_route::routes(&names)?, Some(plan))
    } else if a.to_rotary {
        let routes = nord_lle::rotary_loop::routes(&names, default_routes(&chips));
        (routes, None)
    } else {
        (default_routes(&chips), None)
    };
    let arm: Box<dyn ArmHost> = match (&images.arm, a.no_arm) {
        (Some(im), false) => {
            let t = Instant::now();
            // opt-in `NS4_LLE_FLASH_IMAGE=<.ns4b>`: the library is served as flash
            // (`docs/research/lle-flash-reads.md`); unset, the boot is unchanged
            let flash = nord_lle::library_flash::path_from_env();
            let mut flash_err = None;
            let mut fx_err = None;
            let env_boot_ports = std::env::var(nord_lle::boot_ports::BOOT_PORTS_ENV).ok();
            let keep_boot_ports = a.boot.resolve_keep_boot_ports(env_boot_ports.as_deref())?;
            let mut arm = Arm0::boot_with_budget(
                &im.code,
                &im.sram,
                im.eeprom.as_deref(),
                keep_boot_ports,
                a.boot_budget.unwrap_or(nord_lle::arm::BOOT_BUDGET),
                |m| {
                    if let Some(fx) = a.fx {
                        fx_err = fx.prepare_boot(m, &images).err();
                    }
                    if a.boot.keybed {
                        m.attach_keybed();
                    }
                    if a.boot_gpio_ready {
                        m.add_hook(m.layout.gpio_poll_pc, nord_arm::machine::Hook::GpioReady);
                    }
                    if let Some(p) = &flash {
                        match nord_lle::library_flash::install(m, p) {
                            Ok(line) => eprintln!("{line}"),
                            Err(e) => flash_err = Some(e),
                        }
                    }
                },
            )?;
            if let Some(e) = fx_err {
                return Err(e);
            }
            if let Some(e) = flash_err {
                return Err(format!("{}: {e}", nord_lle::library_flash::ENV));
            }
            if let Some(b) = a.budget {
                arm.set_tick_budget(b);
            }
            // a scripted pedal waits for the firmware's startup read of the pedal jack
            let settled =
                nord_lle::pedal_settle::settle(&mut arm, a.events.iter().map(|(_, e)| e))?;
            if settled > 0 {
                let _ = writeln!(
                    out,
                    "pedal in the script: {settled} ARM ticks run before tick 0"
                );
            }
            let _ = writeln!(
                out,
                "ARM0 booted in {:.2}s ({} virtual insns), {} instructions per tick",
                t.elapsed().as_secs_f64(),
                arm.boot_insns,
                arm.tick_insns
            );
            // with the library served as flash the firmware names its own samples
            if bound.is_none() && flash.is_none() {
                let has_sy = names.iter().any(|n| n == "sy");
                let (found, notes) = a.sample.for_program(
                    &mut arm.machine,
                    sample::user_library().as_deref(),
                    has_sy,
                )?;
                for note in notes {
                    let _ = writeln!(out, "{note}");
                }
                bound = found;
            }
            let host: Box<dyn ArmHost> = match (&bound, a.input) {
                (Some(files), mode) => {
                    let mut bound = match &files.default {
                        Some(f) => BindAtArm::new(arm, f.clone(), a.sample.tick()),
                        None => BindAtArm::layers_only(arm, a.sample.tick()),
                    }
                    .with_irq_delay();
                    for (layer, file) in &files.layers {
                        bound = bound.with_layer_sample(*layer, file.clone());
                    }
                    if a.sample.sty {
                        bound = bound.with_sty();
                    }
                    // with the voice cores' link the firmware's own entry reaches the SY
                    if !nord_lle::sy_pitch::links(&mut chips) {
                        bound = bound.with_pitch_entry();
                    }
                    match (a.fx, mode) {
                        (None, InputMode::Instant) => Box::new(bound),
                        (None, mode) => Box::new(PacedHost::new(bound, mode)),
                        (Some(fx), InputMode::Instant) => Box::new(fx.wrap(bound)),
                        (Some(fx), mode) => Box::new(PacedHost::new(fx.wrap(bound), mode)),
                    }
                }
                (None, mode) => match (a.fx, mode) {
                    (None, InputMode::Instant) => Box::new(arm),
                    (None, mode) => Box::new(PacedHost::new(arm, mode)),
                    (Some(fx), InputMode::Instant) => Box::new(fx.wrap(arm)),
                    (Some(fx), mode) => Box::new(PacedHost::new(fx.wrap(arm), mode)),
                },
            };
            a.boot.wrap(host)?
        }
        (None, false) => return Err(
            "ARM images missing (arm/bank0_CODE.bin, bank0_SRAM.bin); use --no-arm for DSP only"
                .into(),
        ),
        (_, true) => Box::new(FakeArm::default()),
    };
    if let Some(files) = &bound {
        a.sample.attach(&mut chips, files)?;
    }
    // the SY's chain reads the same flash (`docs/research/sy-library-flash.md`)
    if let Some(p) = nord_lle::library_flash::path_from_env().filter(|_| !a.no_arm) {
        nord_lle::sy_library::attach_archive(&mut chips, &p)?;
    }
    let arm: Box<dyn ArmHost> = if a.dsp_messages.is_empty() {
        arm
    } else {
        Box::new(ScheduledMessagesArm::new(arm, a.dsp_messages.clone()))
    };
    let mut e = LleEngine::new(arm, chips, routes, Precision::Exact)?;
    let library_bindings = a.boot.prepare()?;
    if let Some(h) = handles {
        e.attach_handles(h)?;
    }
    e.set_tiers(tiers)?;
    e.bus.set_threads(threads);
    if threads > 1 {
        let _ = writeln!(out, "DSP passes on {} threads", e.bus.threads());
    }
    if a.to_rotary {
        e.set_rotary_loop(nord_lle::rotary_loop::read_plan(&a.dir)?)?;
    }
    let fw_levels = match fw_plan {
        Some(plan) => Some(e.set_fw_routing(plan)?),
        None => None,
    };
    let fir = std::env::var(nord_lle::fx_fir::ENV).ok();
    if fx_fir_wanted(fir.as_deref().filter(|v| !v.is_empty()), &names) {
        e.set_fx_fir()?;
        let _ = writeln!(
            out,
            "FX FIR0 shared by both FX cores ({})",
            nord_lle::fx_fir::ENV
        );
    }
    let pru = std::env::var(nord_lle::pru::ENV).ok();
    if pru_wanted(
        pru.as_deref().filter(|v| !v.is_empty()),
        std::env::var(nord_lle::fw_route::rate::FX_FW_RATE_ENV)
            .ok()
            .as_deref(),
        fw_routing,
        !a.no_arm && ["fx1", "fx2"].iter().all(|n| names.iter().any(|x| x == n)),
    )? {
        e.set_pru_delay()?;
        let _ = writeln!(out, "PRU0 delay memory path ({})", nord_lle::pru::ENV);
    }
    if let Some(note) = a.tier.ignored_note(a.no_arm) {
        let _ = writeln!(out, "{note}");
    }
    if let Some(p) = &a.npno {
        let len = std::fs::metadata(p)
            .map_err(|x| format!("{}: {x}", p.display()))?
            .len();
        if len > nord_sharc::runner::live_flash::MAX_BYTES {
            return Err(format!("{}: {len} bytes exceeds the cap", p.display()));
        }
        e.bind_smp(std::fs::read(p).map_err(|x| format!("{}: {x}", p.display()))?)?;
    }
    let smp_trace_node = if a.trace_smp_voice {
        Some(smp_trace::arm(&mut e)?)
    } else {
        None
    };
    if a.smp_bus_tap {
        let smp = e.node_names().iter().position(|n| n == "smp");
        let tap = nord_lle::golden::fw::SMP_BUS_TAP;
        let set = smp.is_some_and(|i| e.bus.nodes_mut()[i].set_bus_tap(tap));
        if !set {
            return Err("--smp-bus-tap requires an SMP image".into());
        }
    }
    // the served library makes the ARM claim the SY flash, which needs the feed
    let flash_served = !a.no_arm && nord_lle::library_flash::path_from_env().is_some();
    let sy = e.node_names().iter().position(|n| n == "sy");
    if nord_lle::sy_library::service_feed(a.sy_service_feed, flash_served, sy.is_some())? {
        let set = sy.is_some_and(|i| e.bus.nodes_mut()[i].set_service_feed(true));
        if !set {
            return Err("--sy-service-feed requires an SY image".into());
        }
    }
    let sy_trace = sy_trace::arm(&mut e, &a.sy_stores)?;
    if a.irq_tick_step != 0 {
        e.arm
            .machine_dbg()
            .ok_or("--irq-tick-step: this ARM host has no machine")?
            .irq_tick_step = a.irq_tick_step;
    }
    if a.dump_msgs.is_some() || a.delivery {
        e.record_messages();
    }
    if a.synth_tap {
        let tone: Vec<&str> = ["pno2", "org2"]
            .into_iter()
            .filter(|n| names.iter().any(|x| x == n))
            .collect();
        e.set_synth_voice_tap(&tone)?;
    }
    if a.sy_voice_free {
        e.set_sy_voice_free()?;
    }
    let live_env = std::env::var(nord_lle::live_return::ENV).ok();
    let live_return = apply_live_return(
        &mut e,
        a.live_return,
        live_env.as_deref().filter(|v| !v.is_empty()),
        &mut out,
    )?;
    if a.master_clock {
        e.set_return_feed(&[nord_lle::return_feed::Feed::master_clock()])?;
    }
    for &c in &a.arm_counts {
        let _ = arm_peek::count_line(&mut e.arm, c, true);
    }
    if a.flow_comm {
        e.arm
            .machine_dbg()
            .ok_or("--flow-comm: this ARM host has no machine")?
            .flow_census = Some(Default::default());
    }
    if a.return_log > 0 {
        if let Some(r) = e.arm.machine_dbg().and_then(|m| m.dsp_return.as_mut()) {
            r.log_cap = a.return_log;
        }
    }
    let mut probes = a.probes.clone();
    let probe_nodes = dm_probe::resolve(&e, &probes)?;
    let mut watches = a.rwatches.clone();
    let watch_nodes = rwatch::arm(&mut e, &watches)?;
    let (mut host, mut eng) = link(256);
    let mut next = 0;
    let t = Instant::now();
    let mut fault = None;
    let mut libraries_bound = false;
    for tick in 0..a.ticks {
        if !libraries_bound && !library_bindings.is_empty() && tick >= a.boot.bind_after() {
            for line in boot::bind_all(&mut e.arm, &library_bindings, !a.boot.no_dsp_ready, tick)? {
                let _ = writeln!(out, "{line}");
            }
            libraries_bound = true;
        }
        while next < a.events.len() && a.events[next].0 <= tick {
            if !host.events.push(a.events[next].1) {
                return Err(format!(
                    "event ring full at tick {tick} ({} events due)",
                    a.events.len()
                ));
            }
            next += 1;
        }
        e.drain(&mut eng.events);
        if let Err(x) = e.step() {
            fault = Some(x);
            break;
        }
        dm_probe::sample(&mut e, &probe_nodes, &mut probes, tick);
        rwatch::drain(&mut e, &watch_nodes, &mut watches);
        if tick + 1 == a.tier.warmup {
            e.reset_timing();
        }
    }
    let wall = t.elapsed().as_secs_f64();
    let s = &e.stats;
    let virt = s.ticks as f64 / 24_000.0;
    let _ = writeln!(
        out,
        "ran {} ticks ({virt:.3} s virtual) in {wall:.2}s wall = {:.1}x slower than real time",
        s.ticks,
        wall / virt.max(1e-9)
    );
    let _ = writeln!(
        out,
        "passes {}, ARM messages {}, midi events {}, panel {}, unmodelled {}",
        s.passes, s.messages, s.events_midi, s.events_panel, s.events_unmodelled
    );
    if a.sy_voice_free {
        println!(
            "SY idle bits that rose: {}, last idle mask: {:x?}",
            e.sy_idle_edges(),
            e.sy_idle_mask()
        );
    }
    let _ = writeln!(
        out,
        "wall: ARM {:.1} ms, routing {:.1} ms, DSP bus {:.1} ms",
        ms(s.arm_ns),
        ms(s.route_ns),
        ms(s.dsp_ns)
    );
    let _ = writeln!(out, "per-stage levels (peak / rms / first non-zero tick / non-finite count; in = frames the node took, out = frames it produced):");
    for (i, n) in e.node_names().iter().enumerate() {
        let l = &e.bus.node_levels[i];
        let _ = writeln!(
            out,
            "  {n:<5} {:>8.1} ms  short {:>3}  in {}  out {}",
            ms(e.bus.node_ns[i]),
            e.bus.underruns[i],
            stage(&l.input),
            stage(&l.output)
        );
    }
    let r = &e.router;
    let _ = writeln!(
        out,
        "routed {:?}; skipped {}, counted (no chip) {}, L2 forwarded {} dropped {}, bad SMP descriptors {}",
        r.sent, r.skipped, r.counted, r.l2_forwarded, r.l2_dropped, e.stats.bad_descriptors
    );
    if let Some(sr) = e.smp_refill() {
        let _ = writeln!(
            out,
            "SMP refill: descriptors {}, law ok {}, placed {}, rec11 {:?}",
            sr.descriptors, sr.law_ok, sr.placed, sr.rec11
        );
    }
    if let Some(i) = smp_trace_node {
        smp_trace::report(&mut e, i, &mut out);
    }
    if a.sy_service_feed {
        let n: u64 = e.bus.nodes_mut().iter().map(|n| n.checksum_skipped()).sum();
        let _ = writeln!(out, "SY service feed: {n} checksum jobs skipped");
    }
    if let Some(t) = &sy_trace {
        sy_trace::report(&mut e, t, a.sy_store_rows.as_deref(), &mut out)?;
    }
    for line in watches.iter().flat_map(rwatch::Watch::lines) {
        let _ = writeln!(out, "{line}");
    }
    for p in &probes {
        let _ = writeln!(out, "{}", p.line());
    }
    for &c in &a.arm_counts {
        let _ = writeln!(out, "{}", arm_peek::count_line(&mut e.arm, c, false));
    }
    if live_return {
        let words = e.live_words();
        writeln!(out, "live return words (chip, core, DM): {words:x?}")
            .map_err(|x| x.to_string())?;
    }
    if a.flow_comm {
        if let Some(c) = e.arm.machine_dbg().and_then(|m| m.flow_census.as_ref()) {
            out.push_str(&report::flow_comm_text(c, &e.router.seen));
        }
    }
    if a.return_log > 0 {
        if let Some(r) = e.arm.machine_dbg().and_then(|m| m.dsp_return.as_ref()) {
            out.push_str(&arm_peek::return_log_text(r));
        }
    }
    for p in &a.arm_peeks {
        let _ = writeln!(out, "{}", p.line(&mut e.arm));
    }
    let (peak, rms, nz) = level(&e.host().left, &e.host().right);
    let _ = writeln!(out, "host: {} frames, nonzero {nz}, peak {peak:.6}, rms {rms:.6} (DSP frame rate {FRAME_RATE_HZ} Hz, not resampled)", e.host().left.len());
    let _ = writeln!(
        out,
        "precision: requested {:?}, effective {:?}",
        e.requested_precision(),
        e.effective_precision()
    );
    if let Some(x) = &fault {
        let _ = writeln!(out, "FAULT: {x}");
    }
    if let Some(m) = e.arm.machine_dbg() {
        let _ = writeln!(out, "{}", report::masked_line(m.irq_while_masked));
    }
    if first {
        let _ = writeln!(out, "ARM insns {}", e.arm.insns());
    }
    if let (Some(dir), Some(log)) = (&a.dump_msgs, &e.msg_log) {
        write_msgs(dir, e.node_names(), log, e.msg_log_dropped)?;
        if e.router.unrouted_dropped > 0 {
            let _ = writeln!(
                out,
                "TRUNCATED: {} unrouted DM writes were not kept (cap {})",
                e.router.unrouted_dropped, e.router.unrouted_cap
            );
        }
        if let Some(u) = &e.router.unrouted {
            let n = report::write_unrouted(dir, u, e.router.unrouted_dropped)?;
            let _ = writeln!(
                out,
                "wrote {} unrouted DM writes ({n} files) to {}",
                u.len(),
                dir.display()
            );
        }
        let _ = writeln!(out, "wrote {} messages to {}", log.len(), dir.display());
        if e.msg_log_dropped > 0 {
            let _ = writeln!(
                out,
                "TRUNCATED: {} more messages were not logged (cap {})",
                e.msg_log_dropped, e.msg_log_cap
            );
        }
    }
    if let Some(l) = &fw_levels {
        out.push_str(&nord_lle::fw_route::report(l));
    }
    let tier_report = e.tier_report();
    let _ = write!(out, "{}", tiers::report_text(&tier_report));
    let digest = e.digest();
    let _ = writeln!(out, "digest {digest:016x}");
    out.push_str(&digests::lines(&mut e));
    if let (Some(f), true) = (&a.tier.telemetry, first) {
        let doc = tiers::report_json(&tier_report, digest, e.stats.ticks);
        std::fs::write(f, format!("{doc}\n")).map_err(|x| format!("{}: {x}", f.display()))?;
        let _ = writeln!(out, "wrote {}", f.display());
    }
    Ok(Outcome {
        fault,
        digest,
        report: out,
        left: e.host().left.clone(),
        right: e.host().right.clone(),
        ran: tiers::Ran::of(&tier_report),
    })
}

/// A fault in any run is an error (non-zero exit): the report is returned as the error text and
/// carries no determinism claim.
fn fault_exit(faults: &[String], text: &mut String) -> Result<(), String> {
    if faults.is_empty() {
        return Ok(());
    }
    let _ = writeln!(text, "FAULTED, no determinism claim: {faults:?}");
    Err(std::mem::take(text))
}

/// One more run on the baseline tiers, compared with the first run: digest and every host sample
/// must be identical (`tiers::verdict`). A difference is an error (non-zero exit).
fn check_baseline(a: &Args, first: &Outcome) -> Result<String, String> {
    let wanted = a.tier.applied(a.tier.tiers, a.no_arm);
    if wanted == EngineTiers::default() && a.dsp_threads <= 1 {
        return Ok("tier check: the run is the baseline, nothing to compare".into());
    }
    let base = run_once(a, EngineTiers::default(), 1, false)?;
    if let Some(f) = &base.fault {
        return Err(format!("the baseline run faulted: {f}"));
    }
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    let same_host =
        bits(&first.left) == bits(&base.left) && bits(&first.right) == bits(&base.right);
    let line = tiers::verdict(wanted, first.ran, (first.digest, base.digest), same_host)?;
    Ok(if a.dsp_threads > 1 {
        format!("{line}; {} DSP threads against 1", a.dsp_threads)
    } else {
        line
    })
}

fn run(args: &[String]) -> Result<String, String> {
    let a = parse(args)?;
    if a.legacy_sy_two_isrs {
        nord_sharc::runner::sy_rate::set_legacy_sy_two_isrs(true);
    }
    let mut text = String::new();
    let mut digests = Vec::new();
    let mut first: Option<Outcome> = None;
    let mut faults: Vec<String> = Vec::new();
    for i in 0..a.runs {
        let mut o = run_once(&a, a.tier.tiers, a.dsp_threads, i == 0)?;
        let _ = writeln!(text, "== run {} ==\n{}", i + 1, o.report);
        digests.push(o.digest);
        if let Some(f) = o.fault.take() {
            faults.push(format!("run {}: {f}", i + 1));
        }
        first.get_or_insert(o);
    }
    fault_exit(&faults, &mut text)?;
    let same = digests.windows(2).all(|w| w[0] == w[1]);
    let _ = writeln!(
        text,
        "determinism over {} runs: {}",
        a.runs,
        if a.runs < 2 {
            "not checked (1 run)"
        } else if same {
            "IDENTICAL"
        } else {
            "DIFFERENT"
        }
    );
    if let (true, Some(first)) = (a.tier.check_baseline, &first) {
        let line = check_baseline(&a, first)?;
        let _ = writeln!(text, "{line}");
    }
    if let (Some(f), Some(first)) = (&a.wav, first) {
        let (l, r) = (first.left, first.right);
        std::fs::write(f, wav_bytes(&[l, r], FRAME_RATE_HZ as u32))
            .map_err(|e| format!("{f}: {e}"))?;
        let _ = writeln!(text, "wrote {f}");
    }
    Ok(text)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    nord_lle::load::default_iir_accel_on();
    match run(&args) {
        Ok(t) => print!("{t}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}

// The unit tests of the helpers stay in this file (`tools/check_tests.py` counts a source file as
// covered only by a `#[test]` in it); the tests that run whole commands are in the modules below.
#[cfg(test)]
mod helper_tests {
    use super::*;

    #[test]
    fn the_live_return_default_is_skipped_without_a_machine_and_the_flag_is_an_error() {
        let mut e =
            LleEngine::new(FakeArm::default(), Vec::new(), Vec::new(), Precision::Exact).unwrap();
        let mut out = String::new();
        assert_eq!(apply_live_return(&mut e, false, None, &mut out), Ok(false));
        assert!(out.starts_with("live DSP return off:"), "{out}");
        assert!(apply_live_return(&mut e, true, None, &mut out).is_err());
        out.clear();
        assert_eq!(
            apply_live_return(&mut e, false, Some("0"), &mut out),
            Ok(false)
        );
        assert!(out.is_empty(), "opted out: {out}");
    }

    #[test]
    fn a_fault_makes_the_run_an_error_with_no_determinism_claim() {
        let mut t = String::from(
            "report
",
        );
        assert!(fault_exit(&[], &mut t).is_ok());
        let e = fault_exit(&["run 1: boom".into()], &mut t).unwrap_err();
        assert!(
            e.contains("FAULTED") && e.contains("boom") && e.contains("report"),
            "{e}"
        );
    }
}

#[cfg(test)]
#[path = "lle_engine_run/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "lle_engine_run/tier_tests.rs"]
mod tier_tests;
