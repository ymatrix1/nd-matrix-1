//! Which FX wiring a run of `lle_engine_run` gets (`--fx-routing`).
//!
//! The firmware wiring (`nord_lle::fw_route`, read from the images' DMA descriptors) is the
//! default: the `assumed` routes deliver no organ and no synth voice bus, so those programs are
//! silent on them (`docs/research/lle-fx-defaults.md` s4). A run that asks for a stand-in of the
//! assumed wiring, a DSP only run, or images that do not carry every chip of the plan keep the
//! assumed routes. ASSUMED as `fw_route`: the pairing of the rings and the timing.

use nord_lle::fw_route::Plan;

/// What decides the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// `--fx-routing`: `firmware` (`true`), `assumed` (`false`) or not given.
    pub firmware: Option<bool>,
    /// An option that works on the assumed wiring only, or `--no-arm`.
    pub assumed_only: bool,
}

/// The firmware plan of the run, `None` for the assumed routes; the note says why the default fell
/// back to them. `plan` reads the images, `names` are the loaded chips.
pub fn choose(
    asked: Asked,
    names: &[String],
    plan: impl FnOnce() -> Result<Plan, String>,
) -> Result<(Option<Plan>, Option<String>), String> {
    match asked.firmware {
        Some(true) => return plan().map(|p| (Some(p), None)),
        Some(false) => return Ok((None, None)),
        None if asked.assumed_only => return Ok((None, None)),
        None => {}
    }
    let has = |n: &str| names.iter().any(|x| x == n);
    let why = match plan() {
        Ok(p) => {
            let missing = std::iter::once("fx1")
                .chain(p.links.iter().map(|l| l.source))
                .find(|n| !has(n));
            match missing {
                None => return Ok((Some(p), None)),
                Some(n) => format!("no {n} chip"),
            }
        }
        Err(e) => e,
    };
    Ok((None, Some(format!("FX routing: assumed ({why})"))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use nord_lle::fw_route::plan::{Half, Link, RxHalf};
    use nord_lle::fw_route::smp::Slots;

    fn plan() -> Result<Plan, String> {
        let rx = RxHalf {
            base: 0,
            words: Vec::new(),
        };
        Ok(Plan {
            l2: Default::default(),
            links: vec![Link {
                source: "pno2",
                block: 0,
                tx: [Half::new(), Half::new()],
                rx: [rx.clone(), rx],
            }],
            sy: Vec::new(),
            smp: Slots([[0; 2]; 2]),
        })
    }

    #[test]
    fn the_firmware_wiring_is_the_default_where_every_chip_of_the_plan_is_loaded() {
        let all = ["pno2", "fx1"].map(String::from);
        let (p, note) = choose(Asked::default(), &all, plan).unwrap();
        assert!(p.is_some() && note.is_none());
        let (p, note) = choose(Asked::default(), &all[1..], plan).unwrap();
        assert!(p.is_none());
        assert!(note.unwrap().contains("no pno2 chip"));
        let (p, note) = choose(Asked::default(), &all, || Err("no tables".into())).unwrap();
        assert!(p.is_none() && note.unwrap().contains("no tables"));
    }

    #[test]
    fn an_opt_out_or_a_stand_in_keeps_the_assumed_routes_and_by_name_reports_errors() {
        let all = ["pno2", "fx1"].map(String::from);
        for asked in [
            Asked {
                firmware: Some(false),
                assumed_only: false,
            },
            Asked {
                firmware: None,
                assumed_only: true,
            },
        ] {
            assert!(choose(asked, &all, plan).unwrap().0.is_none(), "{asked:?}");
        }
        let by_name = Asked {
            firmware: Some(true),
            assumed_only: false,
        };
        assert!(choose(by_name, &all, || Err("no tables".into())).is_err());
    }
}
