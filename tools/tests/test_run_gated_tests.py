"""Unit tests for tools/run_gated_tests.py, and the guard on ad hoc skip prints."""

from __future__ import annotations

import re
from pathlib import Path

import run_gated_tests as rg

ROOT = Path(__file__).resolve().parents[2]

OUTPUT = """\
running 3 tests
---- a::strict stdout ----
SKIPPED: a::strict (x.rs:1): no image
panicked: NS4_REQUIRE_IMAGES=1, but a check was skipped: ...
---- a::broken stdout ----
panicked: assertion failed
failures:
    a::strict
test result: FAILED. 1 passed; 2 failed; 0 ignored
"""

JUNIT = """<testsuites><testsuite>
<testcase classname="t" name="ok"/>
<testcase classname="t" name="gated"><skipped message="SKIPPED: no image"/></testcase>
<testcase classname="t" name="tool"><skipped message="CCES is not installed"/></testcase>
<testcase classname="t" name="strict">
  <failure message="Failed: NS4_REQUIRE_IMAGES=1, but a check was skipped: SKIPPED: no bank"/>
</testcase>
<testcase classname="t" name="bad"><failure message="assert 1 == 2"/></testcase>
</testsuite></testsuites>"""


def test_skip_lines_are_grouped_by_reason_and_counted_once_per_test() -> None:
    log = "SKIPPED: a (x.rs:1): r\nSKIPPED: a (x.rs:9): r\nSKIPPED: b (y.rs:2): r\nnoise\n"
    groups = rg.rust_skips(log)
    assert groups == {"r": {"a (x.rs:1)", "a (x.rs:9)", "b (y.rs:2)"}}
    assert rg.tests_in(groups) == {"a (x.rs)", "b (y.rs)"}
    assert rg.summary("T", groups)[0] == "## T: 2 test(s)"


def test_a_real_failure_is_told_apart_from_a_strict_skip() -> None:
    assert rg.rust_outcome(OUTPUT, 101) == ["failed: a::broken"]
    assert rg.rust_outcome("error[E0308]", 101) == ["cargo test ran no test (build error?)"]
    crashed = "test result: ok. 1 passed; 0 failed\nSIGSEGV"
    assert rg.rust_outcome(crashed, 101) == [
        "cargo test exit code 101 without a test failure in its output"
    ]


def test_the_pytest_report_splits_data_skips_other_skips_and_failures() -> None:
    data, other, failures = rg.python_outcome(JUNIT)
    assert data == {"no image": {"t::gated"}, "no bank": {"t::strict"}}
    assert other == {"CCES is not installed": {"t::tool"}}
    assert failures == ["failed: t::bad"]


def test_skips_only_fail_the_run_in_strict_mode(monkeypatch, tmp_path) -> None:
    seen = []

    def rust(env, _tmp):
        seen.append(env["NS4_REQUIRE_IMAGES"])
        return {"r": {"a"}}, []

    monkeypatch.setattr(rg, "run_rust", rust)
    report = tmp_path / "report.md"
    assert rg.main(["--only", "rust"]) == 1
    assert rg.main(["--only", "rust", "--allow-skips", "--report", str(report)]) == 0
    assert seen == ["1", "0"]
    assert "Checks not run for lack of local data: 1 test(s)." in report.read_text()


def test_no_test_prints_its_own_skip_line() -> None:
    """A skip that does not go through `nord_testskip::skip` escapes strict mode and the list."""
    own = re.compile(r'println!\(\s*"(?:SKIPPED|skipped:|skipping|[^"]*skipping a test)')
    found = []
    for path in (ROOT / "crates").rglob("*.rs"):
        rel = path.relative_to(ROOT).as_posix()
        # Not about local data: the ARM JIT tests assert their fallback on a host without it.
        if rel.startswith("crates/nord-arm/src/machine/sb/"):
            continue
        # A host limit (no X server), not missing data: strict mode must not require it.
        if rel == "crates/nord-plugin/tests/support/x11_parent.rs":
            continue
        if own.search(path.read_text(encoding="utf-8", errors="replace")):
            found.append(rel)
    assert found == []
