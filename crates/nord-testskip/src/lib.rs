//! The one way a test says "this check did not run" (testing.md, D20: no firmware in git).
//!
//! A test that needs a firmware image, the factory bank or another local file calls [`skip`]
//! and returns early. The line
//!
//! ```text
//! SKIPPED: <test> (<file>:<line>): <reason>
//! ```
//!
//! goes to the stderr handle, so it shows without `--nocapture` (`eprintln!` in a passing test is
//! captured). With [`REQUIRE_ENV`]`=1` the skip panics instead, so the test fails. With
//! [`LOG_ENV`] set the line is also appended to that file; `tools/run_gated_tests.py` uses it.

use std::fmt::Display;
use std::io::Write;
use std::panic::Location;

/// `1` turns every skip into a test failure.
pub const REQUIRE_ENV: &str = "NS4_REQUIRE_IMAGES";

/// File that every skip line is appended to.
pub const LOG_ENV: &str = "NS4_SKIP_LOG";

/// Report a check that will not run. Panics under `NS4_REQUIRE_IMAGES=1`.
///
/// A helper that skips for its caller is `#[track_caller]` too, so the line names the test.
#[track_caller]
pub fn skip(reason: impl Display) {
    let thread = std::thread::current();
    let at = Location::caller();
    let line = line(thread.name(), at.file(), at.line(), &reason.to_string());
    let required = std::env::var(REQUIRE_ENV).is_ok_and(|v| v.trim() == "1");
    report(
        &line,
        required,
        std::env::var_os(LOG_ENV).as_deref().map(Into::into),
    );
}

fn line(test: Option<&str>, file: &str, at: u32, reason: &str) -> String {
    let test = test.unwrap_or("?");
    let file = file.replace('\\', "/");
    format!(
        "SKIPPED: {test} ({file}:{at}): {}",
        reason.replace('\n', " ")
    )
}

#[track_caller]
fn report(line: &str, required: bool, log: Option<std::path::PathBuf>) {
    // One `write` of the whole line each, so lines of parallel tests do not interleave.
    let text = format!("{line}\n");
    let _ = std::io::stderr().write_all(text.as_bytes());
    if let Some(path) = log {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .unwrap_or_else(|e| panic!("{LOG_ENV}={}: {e}", path.display()));
    }
    assert!(
        !required,
        "{REQUIRE_ENV}=1, but a check was skipped: {line}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_names_the_test_the_place_and_the_reason_on_one_line() {
        assert_eq!(
            line(Some("a::b"), "crates\\x\\y.rs", 7, "no\nimage"),
            "SKIPPED: a::b (crates/x/y.rs:7): no image"
        );
        assert_eq!(line(None, "y.rs", 1, "r"), "SKIPPED: ? (y.rs:1): r");
    }

    #[test]
    fn a_skip_is_appended_to_the_log_and_only_fails_when_required() {
        let path = std::env::temp_dir().join(format!("ns4-skip-{}.log", std::process::id()));
        let _ = std::fs::remove_file(&path);
        report("SKIPPED: one", false, Some(path.clone()));
        let failed = std::panic::catch_unwind(|| report("SKIPPED: two", true, Some(path.clone())));
        assert!(failed.is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "SKIPPED: one\nSKIPPED: two\n"
        );
        std::fs::remove_file(&path).unwrap();
    }
}
