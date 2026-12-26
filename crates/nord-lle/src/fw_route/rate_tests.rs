//! The wiring at the firmware FX pass rate, on the synthetic chips of [`super::tests`].

use super::tests::{dm, engine, plan, run, Tone, FW_RATE_MARK, ORGAN_WORD};
use super::*;

#[test]
fn an_fx_pass_takes_the_whole_voice_bus_and_both_organ_frames_of_one_tone_pass() {
    let mut e = engine();
    e.bus.nodes_mut()[1] = Box::new(Tone {
        core: Core::new(&[]),
        n: 0,
    });
    let levels = e.set_fw_routing_at(plan(), true).unwrap();
    assert!(report(&levels).contains("firmware pass rate"));
    run(&mut e);
    for _ in 0..6 {
        e.step().unwrap();
        let n = dm(&mut e, 4).dm_read(0x97).unwrap() / 1000;
        let got: Vec<u32> = (0x90..0x98)
            .map(|a| dm(&mut e, 4).dm_read(a).unwrap())
            .collect();
        let want: Vec<u32> = (0..8).map(|m| 1000 * n + m).collect();
        assert_eq!(got, want, "one pass, not every second sample of two");
        let organ = [0, 1].map(|k| dm(&mut e, 4).dm_read(0x90 + ORGAN_WORD + k).unwrap());
        assert_eq!(organ, [n, n + 100], "n={n}");
    }
}

#[test]
fn only_the_opt_in_switches_both_fx_nodes_to_the_firmware_rate() {
    for on in [false, true] {
        let mut e = engine();
        let levels = e.set_fw_routing_at(plan(), on).unwrap();
        assert_eq!(report(&levels).contains("firmware pass rate"), on);
        // nodes 0..4 are tone chips, 4 and 5 the FX cores
        let marked: Vec<u32> = (0..6)
            .map(|n| dm(&mut e, n).dm_read(FW_RATE_MARK).unwrap())
            .collect();
        let fx = u32::from(on);
        assert_eq!(marked, [0, 0, 0, 0, fx, fx], "on={on}");
    }
}
