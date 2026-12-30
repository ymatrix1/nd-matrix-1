"""`gated_ci.py`: the pinned download, the fresh unpack and a report that leaks no test output."""

from __future__ import annotations

import subprocess
import zipfile
from pathlib import Path

import gated_ci as g
import nord_os_urls
import pytest

ROOT = Path(__file__).resolve().parents[2]
EXE = nord_os_urls.file_name(g.VERSION, "exe")

OUTPUT = """running 3 tests
test a::passes ... ok
test a::fails ... FAILED

failures:

---- a::fails stdout ----
thread 'a::fails' (12) panicked at crates/x/src/a.rs:7:5:
assertion `left == right` failed
  left: [3735928559, 3405691582]
 right: []

failures:
    a::fails

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out

error: test failed, to rerun pass `-p x --lib`
"""


def test_a_download_with_another_hash_is_deleted_and_refused(tmp_path):
    archive = tmp_path / "u.zip"
    archive.write_bytes(b"not the update")
    with pytest.raises(SystemExit, match="nothing was unpacked"):
        g.verify(archive)
    assert not archive.exists()


def test_unpack_takes_only_the_updater_into_a_new_directory(tmp_path):
    good, bad = tmp_path / "good.zip", tmp_path / "bad.zip"
    with zipfile.ZipFile(good, "w") as z:
        z.writestr(EXE, b"MZ")
    with zipfile.ZipFile(bad, "w") as z:
        z.writestr("../x.py", b"")
    assert g.unpack(good, tmp_path / "out").read_bytes() == b"MZ"
    with pytest.raises(FileExistsError):
        g.unpack(good, tmp_path / "out")
    with pytest.raises(SystemExit, match="exactly the expected"):
        g.unpack(bad, tmp_path / "out2")


def test_a_failed_vendor_step_tells_its_name_and_not_its_output(monkeypatch, capsys):
    done = subprocess.CompletedProcess([], 3, stdout=b"deadbeef", stderr=b"deadbeef")
    monkeypatch.setattr(g.subprocess, "run", lambda *a, **k: done)
    with pytest.raises(SystemExit) as e:
        g.quiet(["x"], "the step")
    assert "the step failed with exit code 3" in str(e.value)
    assert "deadbeef" not in str(e.value) + capsys.readouterr().out


def test_failures_are_names_and_source_lines_only():
    assert g.rust_failures(OUTPUT, 101) == ["a::fails (crates/x/src/a.rs:7)"]
    assert g.rust_failures("secret 0x1234", 101) == ["cargo test exit code 101 (output withheld)"]
    assert g.rust_failures("", 0) == ["cargo test ran no test"]


CRASH = """     Running tests/boom.rs (target/debug/deps/boom-1)

running 1 test
error: test failed, to rerun pass `-p x --test boom`

Caused by:
  process didn't exit successfully: `boom-1` (signal: 6, SIGABRT)
"""


def test_a_crash_is_listed_beside_named_failures():
    both = "     Running unittests src/lib.rs (x)\n" + OUTPUT + CRASH
    assert g.rust_failures(both, 101) == [
        "a::fails (crates/x/src/a.rs:7)",
        "test binary crashed: -p x --test boom",
    ]
    silent = "     Running tests/q.rs (q)\nerror: test failed, to rerun pass `-p x --test q`\n"
    assert g.rust_failures(OUTPUT + silent, 101)[-1] == "test binary crashed: -p x --test q"


def test_the_target_is_read_without_a_package_and_never_dropped():
    one_package = CRASH.replace("-p x --test boom", "--test boom")
    assert g.rust_failures(one_package, 101) == ["test binary crashed: --test boom"]
    odd = OUTPUT + "\nerror: test failed, to rerun pass something else\n"
    assert "a test binary failed and its name could not be read" in g.rust_failures(odd, 101)


def test_a_failure_count_above_the_names_read_is_listed():
    unread = OUTPUT.replace("1 passed; 1 failed", "0 passed; 2 failed")
    assert g.rust_failures(unread, 101)[-1] == "test binary failed, names not read: -p x --lib"
    assert g.rust_failures(OUTPUT, -9)[-1] == "cargo test exit code -9 (output withheld)"


def test_cargo_runs_without_colour(monkeypatch):
    seen = {}

    def run(args, **kw):
        seen.update(kw["env"])
        return subprocess.CompletedProcess(args, 0, stdout="")

    monkeypatch.setattr(g.subprocess, "run", run)
    g.cargo(["cargo"], {"CARGO_TERM_COLOR": "always"})
    assert seen["CARGO_TERM_COLOR"] == "never"


def test_a_pytest_that_dies_after_writing_its_report_is_a_failure(monkeypatch, tmp_path):
    def run(args, **kw):
        (tmp_path / "pytest.xml").write_text("<testsuites/>")
        return subprocess.CompletedProcess(args, 3)

    monkeypatch.setattr(g.subprocess, "run", run)
    assert g.run_python({}, tmp_path)[2] == ["pytest exit code 3 (output withheld)"]


def test_the_report_keeps_needs_bank_failures_visible_and_apart():
    bank = "without_the_entry_the_voice_is_a_dc_level (crates/x.rs:1)"
    skips = {"reason with secret": {"t::a (crates/y.rs:4)", "t::b (crates/y.rs:4)"}}
    text = g.report(5, skips, [bank, "new_one (crates/z.rs:2)"], (9, 1, []))
    new, expected = text.split("### Failures of tests that need factory bank fixtures")
    assert "new_one" in new and bank not in new
    assert bank in expected and "- crates/y.rs:4: 2" in expected
    assert "| Rust | 5 | 2 | 2 |" in text and "secret" not in text


def test_the_job_is_green_only_when_exactly_the_listed_tests_fail(monkeypatch, tmp_path):
    exe = tmp_path / "exe"
    exe.write_bytes(b"")
    monkeypatch.setattr(g, "test_env", lambda _: {"NS4_OS_UPDATE_166": str(exe)})
    monkeypatch.delenv("GITHUB_STEP_SUMMARY", raising=False)
    listed = [f"{name} (crates/x.rs:1)" for name in sorted(g.NEEDS_BANK)]

    def job(rust, python=()):
        monkeypatch.setattr(g, "run_rust", lambda *_: (1, {}, rust))
        monkeypatch.setattr(g, "run_python", lambda *_: (1, 0, list(python)))
        return g.run()

    assert job(listed) == 0
    assert job([*listed, "new_one (crates/z.rs:2)"]) == 1
    assert job([*listed, "test binary crashed: -p x --lib"]) == 1
    assert job(listed, ["failed: t::x"]) == 1
    assert job(listed[1:]) == 1
    assert job([]) == 1


def test_every_name_the_driver_lists_is_a_real_test():
    sources = "".join(p.read_text(errors="replace") for p in (ROOT / "crates").rglob("*.rs"))
    for name in g.NEEDS_BANK | {g.ALONE}:
        assert sources.count(f"fn {name}(") == 1, name


def test_tests_get_the_data_variables_and_no_github_command_file():
    env = g.test_env({"GITHUB_STEP_SUMMARY": "/s", "GITHUB_ENV": "/e", "PATH": "/bin"})
    assert not [k for k in env if k.startswith("GITHUB_")]
    assert env["PATH"] == "/bin" and env["NS4_REQUIRE_IMAGES"] == "0"
    assert "NS4_FACTORY_BACKUP" not in env


def test_the_bridge_off_test_runs_without_the_wave_tables(monkeypatch, tmp_path):
    seen = []

    def cargo(args, env):
        seen.append((args, "NS4_WAVE_TABLES" in env))
        return 0, "test result: ok. 1 passed; 0 failed"

    monkeypatch.setattr(g, "cargo", cargo)
    passed, _, problems = g.run_rust({"NS4_WAVE_TABLES": "x"}, tmp_path)
    assert (passed, problems) == (2, [])
    assert seen[0][1] and seen[0][0][-2:] == ["--skip", g.ALONE]
    assert not seen[1][1] and seen[1][0][-2:] == ["--exact", g.ALONE]


def test_the_workflow_cannot_run_for_a_pull_request_and_keeps_nothing():
    text = (ROOT / ".github/workflows/firmware-gated.yml").read_text(encoding="utf-8")
    code = "\n".join(line.split("#", 1)[0] for line in text.splitlines())
    for banned in ("pull_request", "workflow_run", "secrets.", "rust-cache", "actions/cache"):
        assert banned not in code, banned
    assert "upload-artifact" not in code and "enable-cache: false" in code
    assert "github.ref == 'refs/heads/main'" in code
    assert "permissions:\n  contents: read\n" in code
