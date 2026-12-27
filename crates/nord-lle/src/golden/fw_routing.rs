//! Opt-in firmware FX routing for the golden path (`NS4_LLE_FW_ROUTING=1`, default OFF).
//!
//! `lle_golden` wires the FX cores with `load::default_routes`, which never delivers the synth
//! voice buses, so its synth programs are silent unless the unity gain tap is on
//! (`golden::synth_tap`). This module lets a [`World`] ask the golden run for the wiring of
//! `lle_engine_run --fx-routing firmware` (`crate::fw_route`, D482), where the voice reaches FX
//! core 1 after the firmware's own output stage
//! (`docs/research/synth-voice-output-stage.md`).
//!
//! * The provenance tags are those of `crate::fw_route` (addresses from the image descriptors,
//!   pairing and timing assumed; `docs/research/lle-fx-routing.md`).
//! * The routing is a pass hook, which the bus replays do not run, so a routed world supplies no
//!   replay nodes and the matrix lists the replay rows as skipped.
//! * Off, every default pin and digest is unchanged; on, the firmware fingerprint changes (D22).

use super::world::{fingerprint, Built, World};
use crate::arm::ArmHost;
use crate::engine::LleEngine;
use crate::fw_route::plan::Link;
use crate::fw_route::rate;

/// Environment variable that turns the routing on (strict parse, like `NS4_LLE_BOOT_PORTS`).
pub const FW_ROUTING_ENV: &str = "NS4_LLE_FW_ROUTING";

/// Strict parser for [`FW_ROUTING_ENV`]: `1`, `true` or `yes` (ASCII case-insensitive, trimmed).
pub fn parse_env(value: Option<&str>) -> bool {
    crate::boot_ports::parse_env(value)
}

/// True when [`FW_ROUTING_ENV`] asks for the routing.
pub fn enabled() -> bool {
    parse_env(std::env::var(FW_ROUTING_ENV).ok().as_deref())
}

/// Replaces the routes of `built` with those of the routed wiring when `routing` is on.
pub fn reroute(built: &mut Built, routing: bool) -> Result<(), String> {
    if routing {
        let names: Vec<String> = built.chips.chips.iter().map(|c| c.name.clone()).collect();
        built.routes = crate::fw_route::routes(&names)?;
    }
    Ok(())
}

/// Turns the routing on in `e` when `world` supplies a plan; a no-op otherwise. The engine must
/// have been built with `fw_route::routes`. A scenario loads a subset of the chips, so the
/// strips of the chips it leaves out are not delivered, and the run says which.
pub fn apply<A: ArmHost>(world: &dyn World, e: &mut LleEngine<A>) -> Result<(), String> {
    let Some(mut plan) = world.fw_plan()? else {
        return Ok(());
    };
    if world.synth_tap() {
        // the tap adds the voices to buses the routed wiring does not deliver
        return Err("NS4_LLE_SYNTH_TAP has no effect under NS4_LLE_FW_ROUTING: set one".into());
    }
    let left_out = keep_loaded(&mut plan.links, e.node_names());
    if !left_out.is_empty() {
        eprintln!(
            "firmware routing: {} not in this scenario, no strip from them",
            left_out.join(", ")
        );
    }
    // the golden pins keep the half rate unless the variable names the firmware's
    let rate = std::env::var(rate::FX_FW_RATE_ENV).ok();
    e.set_fw_routing_at(plan, rate::requested(rate.as_deref()))
        .map(drop)
}

/// Keeps the links whose transmitter is among `names`; returns the transmitters left out.
fn keep_loaded(links: &mut Vec<Link>, names: &[String]) -> Vec<&'static str> {
    let mut left_out = Vec::new();
    links.retain(|l| {
        let loaded = names.iter().any(|n| n == l.source);
        if !loaded && !left_out.contains(&l.source) {
            left_out.push(l.source);
        }
        loaded
    });
    left_out
}

/// The fingerprint of a run: `base`, mixed with the routing only when it is on.
pub fn mix_fingerprint(base: u64, routing: bool) -> u64 {
    if routing {
        fingerprint([&base.to_le_bytes()[..], b"fw_routing"])
    } else {
        base
    }
}

/// Why a routed world supplies no replay nodes.
pub fn no_replay(routing: bool) -> Result<(), String> {
    if routing {
        return Err(format!(
            "{}: the firmware routing is a pass hook the replays do not run",
            super::NO_SEND_NODES
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fw_route::smp::Slots;
    use crate::fw_route::Plan;
    use crate::golden::run::run_engine;
    use crate::golden::scenario::{find, Scenario};
    use crate::golden::synth::SynthWorld;
    use crate::tiers::EngineTiers;
    use nord_sharc::runner::audio_bus::BusNode;

    /// The synthetic chips (no FX core 1) with a plan, or with a plan that cannot be read.
    struct PlanWorld {
        readable: bool,
        tap: bool,
    }

    impl World for PlanWorld {
        fn label(&self) -> String {
            "plan-world".into()
        }
        fn fingerprint(&self, sc: &Scenario) -> u64 {
            SynthWorld.fingerprint(sc)
        }
        fn build(&self, sc: &Scenario) -> Result<Built, String> {
            SynthWorld.build(sc)
        }
        fn send_nodes(&self, sc: &Scenario) -> Result<Vec<Box<dyn BusNode + Send>>, String> {
            SynthWorld.send_nodes(sc)
        }
        fn synth_tap(&self) -> bool {
            self.tap
        }
        fn fw_plan(&self) -> Result<Option<Plan>, String> {
            if !self.readable {
                return Err("no descriptor tables".into());
            }
            Ok(Some(Plan {
                l2: Default::default(),
                links: Vec::new(),
                sy: Vec::new(),
                smp: Slots([[0; 2]; 2]),
            }))
        }
    }

    #[test]
    fn the_env_parser_is_strict() {
        for on in ["1", "true", " YES "] {
            assert!(parse_env(Some(on)), "{on:?}");
        }
        for off in ["0", "on", ""] {
            assert!(!parse_env(Some(off)), "{off:?}");
        }
        assert!(!parse_env(None));
    }

    #[test]
    fn a_world_without_a_plan_runs_as_before() {
        assert!(SynthWorld.fw_plan().unwrap().is_none());
    }

    #[test]
    fn a_plan_reaches_the_engine_and_an_unreadable_one_stops_the_run() {
        let sc = find("org-key").unwrap();
        let run = |readable| {
            let world = PlanWorld {
                readable,
                tap: false,
            };
            run_engine(&world, sc, 40, EngineTiers::default())
        };
        let plain = run_engine(&SynthWorld, sc, 40, EngineTiers::default()).unwrap();
        // the routing stops the bus from writing the FX input, so FX core 1 reads other frames
        let routed = run(true).unwrap();
        assert_ne!(routed.pin.streams["fx1"], plain.pin.streams["fx1"]);
        let why = run(false).err().unwrap();
        assert!(why.contains("no descriptor tables"), "{why}");
    }

    #[test]
    fn the_unity_tap_and_the_routing_are_refused_together() {
        let world = PlanWorld {
            readable: true,
            tap: true,
        };
        let why = run_engine(&world, find("org-key").unwrap(), 2, EngineTiers::default())
            .err()
            .unwrap();
        assert!(why.contains("set one"), "{why}");
    }

    #[test]
    fn only_a_routed_build_sends_fx_core_1_alone_to_the_host() {
        let sc = find("org-key").unwrap();
        let mut built = SynthWorld.build(sc).unwrap();
        let before = format!("{:?}", built.routes);
        reroute(&mut built, false).unwrap();
        assert_eq!(format!("{:?}", built.routes), before);
        reroute(&mut built, true).unwrap();
        assert_eq!(built.routes.len(), 1);
        assert_eq!(built.chips.chips[built.routes[0].from].name, "fx1");
    }

    #[test]
    fn only_the_strips_of_loaded_chips_stay() {
        use crate::fw_route::plan::{Half, RxHalf};
        let link = |source| {
            let tx = Half::new();
            let rx = RxHalf {
                base: 0,
                words: Vec::new(),
            };
            Link {
                source,
                block: 0,
                tx: [tx.clone(), tx],
                rx: [rx.clone(), rx],
            }
        };
        let mut links = vec![link("org1"), link("pno2"), link("org1"), link("org2")];
        let names = ["pno2", "fx1"].map(String::from);
        assert_eq!(keep_loaded(&mut links, &names), ["org1", "org2"]);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].source, "pno2");
    }

    #[test]
    fn the_fingerprint_and_the_replays_change_only_when_on() {
        assert_eq!(mix_fingerprint(7, false), 7);
        assert_ne!(mix_fingerprint(7, true), 7);
        assert!(no_replay(false).is_ok());
        let why = no_replay(true).unwrap_err();
        assert!(why.starts_with(crate::golden::NO_SEND_NODES), "{why}");
    }
}
