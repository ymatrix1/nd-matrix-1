//! A named OS update file that cannot be used stops the B3 scanner comparisons instead of letting
//! them run on the native fallback. One test in its own process: it sets `NS4_WAVE_TABLES`.

use nord_core::bench_cli;
use nord_core::render_opts::FirmwareOptions;

#[test]
fn an_unusable_os_file_is_an_error_not_a_silent_fallback() {
    std::env::set_var("NS4_WAVE_TABLES", "/nonexistent/os-update.exe");
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    // without the WAVE bank, whose own default would report the file first
    let parse = |on: &str| {
        FirmwareOptions::from_args(&args(&["--no-synth-wave-bank", "--b3-scanner-only", on]))
    };
    assert!(parse("on").is_err());
    let off = parse("off");
    assert!(off.is_ok(), "{off:?}");
    for scenario in ["organ-b3-scanner-only", "organ-b3-exact"] {
        let run = bench_cli::cli(&args(&["--scenario", scenario]));
        assert!(run.is_err(), "{scenario}: {run:?}");
    }
}
