//! `os-update-status`: which runtime loaders can read one Nord OS update file.
//!
//! ```text
//! os-update-status <Nord OS update .zip|.exe|.dmg|container>
//! ```
//!
//! One `key value` pair per line, derived values only (sizes, hashes, counts, error text). The
//! loaders cache per process, so one process reads one file; `tools/ns4_update_matrix.py` runs it
//! once per version and builds the table.

use std::path::Path;
use std::process::ExitCode;

use nord_arm::machine::layout::{Layout, Source};
use nord_core::{dsp_image, engine, firmware_setting, oled_font, organ, os_update, piano};

const USAGE: &str = "usage: os-update-status <Nord OS update file>";
/// Set for the loaders that find the update file through the environment.
const WAVE_TABLES_ENV: &str = "NS4_WAVE_TABLES";

/// `ok` or `fail: <reason>` on one line.
fn verdict<T>(r: Result<T, String>, ok: impl FnOnce(T) -> String) -> String {
    match r {
        Ok(v) => ok(v),
        Err(e) => format!("fail: {}", e.replace('\n', " ")),
    }
}

/// A status function that returns `Ok(false)` saw no file at all, which is a fault here.
fn flag(r: Result<bool, String>) -> String {
    verdict(
        r.and_then(|on| if on { Ok(()) } else { Err("not loaded".into()) }),
        |()| "ok".into(),
    )
}

fn boot(code: &[u8]) -> String {
    match Layout::resolve(code) {
        Err(e) => format!("fail: {}", e.to_string().replace('\n', " ")),
        Ok(r) => match r.source {
            Source::Discovered => "ok".into(),
            Source::Mixed => format!("ok: {} from the table", r.from_table.len()),
        },
    }
}

fn dsp_images(code: &[u8]) -> Vec<(String, String)> {
    (0..5)
        .map(|i| {
            let v = verdict(dsp_image::image_of(code, i), |img| {
                format!(
                    "{} B fnv1a64 {:016x}",
                    img.len(),
                    firmware_setting::fnv1a64(img)
                )
            });
            (format!("dsp_image{i}"), v)
        })
        .collect()
}

/// All `(key, value)` rows for the update file at `path`; `NS4_WAVE_TABLES` must name it.
fn report(path: &Path) -> Result<Vec<(String, String)>, String> {
    let raw = os_update::read_capped(path)?;
    let container = os_update::extract_firmware_container(&raw)?;
    let (code, version) = dsp_image::bank0_code_and_version(path)?;
    let mut rows: Vec<(String, String)> = vec![
        (
            "version".into(),
            version.map_or("unknown".into(), |v| v.to_string()),
        ),
        ("container_len".into(), container.len().to_string()),
        (
            "container_fnv".into(),
            format!("{:016x}", firmware_setting::fnv1a64(&container)),
        ),
        ("code_len".into(), code.len().to_string()),
        (
            "code_fnv".into(),
            format!("{:016x}", firmware_setting::fnv1a64(&code)),
        ),
        ("boot".into(), boot(&code)),
    ];
    rows.extend(dsp_images(&code));
    let wave = verdict(firmware_setting::info(path), |s| {
        s.rsplit("WAVE tables: ").next().unwrap_or("?").to_string()
    });
    let fonts = verdict(oled_font::install_from_path(path), |n| n.to_string());
    rows.extend(
        [
            ("wave_tables", wave),
            ("fonts", fonts),
            ("bass", flag(organ::b3_bass_firmware_status())),
            ("b3_key_weights", flag(organ::b3_key_weights_status())),
            ("b3_wheel_law", flag(organ::b3_wheel_law_status())),
            ("b3_perc_weights", flag(organ::b3_perc_weights_status())),
            ("farfisa", flag(organ::farfisa_firmware_status())),
            ("vox", flag(organ::vox_firmware_status())),
            ("pipe2_wave", flag(organ::pipe2_wave_status())),
            ("pipe_steps", flag(organ::pipe_steps_status())),
            (
                "piano_resonance",
                flag(piano::resonance_voices::resonance_voices_status()),
            ),
            (
                "piano_release",
                flag(piano::shaped_release::shaped_release_status()),
            ),
            (
                "piano_timbre",
                verdict(
                    piano::timbre_filter::load(path.to_str())
                        .and_then(|t| t.map(|_| ()).ok_or_else(|| "not loaded".to_string())),
                    |()| "ok".into(),
                ),
            ),
            (
                "velocity_curves",
                flag(engine::fw_velocity_curves::velocity_curves_status()),
            ),
        ]
        .map(|(k, v)| (k.to_string(), v)),
    );
    Ok(rows)
}

fn run(args: &[String]) -> Result<String, String> {
    let [path] = args else {
        return Err(USAGE.into());
    };
    let rows = report(Path::new(path))?;
    Ok(rows.iter().map(|(k, v)| format!("{k} {v}\n")).collect())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [path] = args.as_slice() {
        // Before any thread exists and before the first loader reads it.
        std::env::set_var(WAVE_TABLES_ENV, path);
    }
    match run(&args) {
        Ok(s) => {
            print!("{s}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_needs_exactly_one_readable_file() {
        assert_eq!(run(&[]).unwrap_err(), USAGE);
        assert!(run(&["/no/such/update.zip".into()])
            .unwrap_err()
            .contains("/no/such/update.zip"));
    }

    #[test]
    fn verdicts_are_one_line_and_an_unloaded_table_is_a_failure() {
        assert_eq!(flag(Ok(true)), "ok");
        assert_eq!(flag(Ok(false)), "fail: not loaded");
        assert_eq!(flag(Err("a\nb".into())), "fail: a b");
    }

    #[test]
    fn a_stub_image_has_no_boot_layout_and_no_dsp_images() {
        assert!(boot(&[0u8; 64]).starts_with("fail: "));
        let rows = dsp_images(&[0u8; 64]);
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|(_, v)| v.starts_with("fail: ")));
    }
}
