//! Tests of `lle_engine_run`: arguments, replay files, the report lines and the DSP-only run.
use super::*;
use nord_core::lle_io::LleEvent;
use nord_lle::keybed::InputMode;
use nord_lle::tick_budget::TickBudget;

fn v(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn arguments_and_events_parse() {
    let a = parse(&v(&[
        "--dir",
        "d",
        "--ticks",
        "5",
        "--runs",
        "3",
        "--note-on",
        "10:60:100",
        "--note-off",
        "4:60",
        "--no-arm",
    ]))
    .unwrap();
    assert_eq!((a.ticks, a.runs, a.no_arm), (5, 3, true));
    assert_eq!(a.events[0].0, 4, "events are sorted by tick");
    assert!(matches!(
        a.events[1].1,
        LleEvent::NoteOn {
            note: 60,
            velocity: 100,
            ..
        }
    ));
    for bad in [
        &["--ticks", "5"][..],
        &["--dir", "d", "--runs", "0"],
        &["--dir", "d", "--bogus"],
        &["--dir", "d", "--note-on", "1:2"],
        &["--dir", "d", "--note-on", "1:300:1"],
        &["--dir"],
    ] {
        assert!(parse(&v(bad)).is_err(), "{bad:?}");
    }
}

#[test]
fn a_directory_with_no_images_runs_dsp_only_and_reports_everything_missing() {
    let dir = std::env::temp_dir().join(format!("lle_engine_run_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_string_lossy().into_owned();
    let e = run(&v(&["--dir", &d])).unwrap_err();
    assert!(e.contains("ARM images missing"), "{e}");
    let t = run(&v(&[
        "--dir", &d, "--no-arm", "--ticks", "10", "--runs", "2",
    ]))
    .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(t.contains("determinism over 2 runs: IDENTICAL"), "{t}");
    // the run asks for the live return by default; a double has no machine, so it says so
    if std::env::var_os(nord_lle::live_return::ENV).is_none() {
        assert!(t.contains("live DSP return off:"), "{t}");
    }
    assert!(t.contains("missing"), "{t}");
    assert!(run(&v(&["--dir", "/no/such/dir"])).is_err());
}

#[test]
fn input_mode_defaults_to_the_old_path_and_rejects_unknown_values() {
    assert_eq!(
        parse(&v(&["--dir", "d"])).unwrap().input,
        InputMode::Instant
    );
    let a = parse(&v(&["--dir", "d", "--input-mode", "paced"])).unwrap();
    assert_eq!(a.input, InputMode::Paced);
    assert!(parse(&v(&["--dir", "d", "--input-mode", "fast"])).is_err());
    assert!(parse(&v(&["--dir", "d", "--input-mode"])).is_err());
    let k = parse(&v(&["--dir", "d", "--keybed"])).unwrap();
    assert!(k.boot.keybed);
    assert!(parse(&v(&["--dir", "d", "--keybed", "--input-mode", "paced"])).is_err());
}

#[test]
fn the_tick_budget_and_delivery_flags_parse_and_default_off() {
    let d = parse(&v(&["--dir", "d"])).unwrap();
    assert_eq!((d.budget, d.delivery), (None, false));
    for (arg, want) in [
        ("hardware", TickBudget::Hardware),
        ("legacy", TickBudget::Legacy),
        ("12500", TickBudget::Insns(12_500)),
    ] {
        let a = parse(&v(&["--dir", "d", "--tick-budget", arg, "--delivery"])).unwrap();
        assert_eq!((a.budget, a.delivery), (Some(want), true));
    }
    for bad in ["0", "fast", ""] {
        assert!(parse(&v(&["--dir", "d", "--tick-budget", bad])).is_err());
    }
    assert!(parse(&v(&["--dir", "d", "--tick-budget"])).is_err());
}

/// End to end on the local images (`NS4_LLE_DIR`, with `arm/eeprom.bin` holding a program that has
/// a sample layer) and any library sample (`NS4_LLE_SAMPLE=<.nsmp4>`); `SKIPPED` without them.
#[test]
fn with_the_link_the_voice_core_writes_the_sy_pitch_entry_of_the_struck_key() {
    let (Ok(dir), Ok(sample)) = (
        std::env::var("NS4_LLE_DIR"),
        std::env::var("NS4_LLE_SAMPLE"),
    ) else {
        nord_testskip::skip("NS4_LLE_DIR and NS4_LLE_SAMPLE are not both set");
        return;
    };
    let report = run(&v(&[
        "--dir",
        &dir,
        "--ticks",
        "4000",
        "--runs",
        "1",
        "--note-on",
        "2000:60:100",
        "--keep-boot-ports",
        "--volume",
        "127",
        "--sample",
        &sample,
        "--probe",
        "sy:0x9354a:1",
        "--probe",
        "sy:0x9242d:1",
    ]))
    .unwrap();
    // FPACK of the pitch word of key 60 (`step_join::entry_for_key`), and a moving step
    let entry = nord_core::sinc::step_join::entry_for_key(60);
    let line = |at: &str| {
        report
            .lines()
            .find(|l| l.starts_with(&format!("probe sy:{at}+1")))
            .unwrap_or_else(|| panic!("{report}"))
    };
    assert!(
        line("0x9354a").ends_with(&format!("last [{entry:08x}]")),
        "{report}"
    );
    assert!(!line("0x9242d").ends_with("last [00000000]"), "{report}");
}

#[test]
fn the_fx_fir_is_on_by_default_when_both_fx_cores_are_loaded() {
    let both = ["fx1", "fx2"].map(String::from);
    let one = ["pno1", "fx1"].map(String::from);
    assert!(fx_fir_wanted(None, &both));
    assert!(!fx_fir_wanted(None, &one));
    assert!(!fx_fir_wanted(Some("0"), &both));
    // by name it is asked for anyway, and `set_fx_fir` then reports the missing chip
    assert!(fx_fir_wanted(Some("1"), &one));
}

#[test]
fn the_pru_delay_path_is_the_default_where_it_can_run() {
    assert_eq!(pru_wanted(None, None, true, true), Ok(true));
    // the default stays off where the path cannot run, without an error
    assert_eq!(pru_wanted(None, None, false, true), Ok(false));
    assert_eq!(pru_wanted(None, Some("0"), true, true), Ok(false));
    assert_eq!(pru_wanted(None, None, true, false), Ok(false));
    assert_eq!(pru_wanted(Some("0"), None, true, true), Ok(false));
    // by name it is refused without the routing and rate
    assert_eq!(pru_wanted(Some("1"), None, true, false), Ok(true));
    assert!(pru_wanted(Some("1"), Some("0"), true, true).is_err());
    assert!(pru_wanted(Some("1"), None, false, true).is_err());
}

/// The binary runs the pedal settle for a `--cc` hold pedal and for nothing else. Needs the local
/// images (`NS4_LLE_DIR`); prints `SKIPPED` without them.
#[test]
fn a_scripted_hold_pedal_settles_the_arm_before_tick_0() {
    let Ok(dir) = std::env::var("NS4_LLE_DIR") else {
        nord_testskip::skip("NS4_LLE_DIR not set");
        return;
    };
    let base = ["--dir", &dir, "--ticks", "1", "--runs", "1"];
    let said = |extra: &[&str]| run(&v(&[&base[..], extra].concat())).unwrap();
    let line = "pedal in the script: 20200 ARM ticks run before tick 0";
    assert!(said(&["--cc", "0:64:127"]).contains(line));
    assert!(!said(&["--cc", "0:4:127"]).contains("pedal in the script"));
}
