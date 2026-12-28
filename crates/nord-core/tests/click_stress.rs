//! The click detector over the stress scenarios on the built-in (synthetic) sounds. A ratchet:
//! the counts below are what the engine does today (`docs/research/click-detector.md`); they may
//! only go down.

use nord_core::cbin::ProgramDecoded;
use nord_core::click::stress::{run, scenarios, Report};
use nord_core::engine::Stage4Engine;

const FS: f32 = 48_000.0;

fn reports() -> Vec<Report> {
    // The FX chains are big values in a debug build.
    std::thread::Builder::new()
        .stack_size(64 * 1024 * 1024)
        .spawn(|| {
            let mut other = ProgramDecoded::default();
            other.global.master_compressor = 5.0;
            let programs = [ProgramDecoded::default(), other];
            scenarios(FS, programs.len())
                .iter()
                .map(|s| run(&mut Stage4Engine::new(FS), s, &programs))
                .collect()
        })
        .unwrap()
        .join()
        .unwrap()
}

/// `(scenario, most findings allowed)`.
const BASELINE: [(&str, usize); 6] = [
    // D1979: the B3 key transient is the firmware's weight step, which the detector reports at
    // two note-offs (chords 0 to 1, program 2 to 4). It is the instrument's click, not a defect.
    ("chords", 1),
    ("pedal", 0),
    ("steal", 0),
    ("retrigger", 0),
    ("program", 4),
    ("params", 4),
];

#[test]
fn stress_scenarios_click_no_more_than_the_baseline() {
    let all = reports();
    let mut worse = Vec::new();
    for (r, (name, most)) in all.iter().zip(BASELINE) {
        assert_eq!(r.scenario, name);
        println!(
            "{name}: {} findings, peak {:.3}, would clip {}",
            r.events.len(),
            r.peak,
            r.would_clip
        );
        for e in &r.events {
            println!("  {e:?}");
        }
        assert!(r.peak > 0.0 && r.peak <= 1.0, "{name}: peak {}", r.peak);
        if r.events.len() > most {
            worse.push((name, r.events.len(), most));
        }
    }
    assert!(
        worse.is_empty(),
        "more findings than the baseline: {worse:?}"
    );
}
