#!/usr/bin/env python3
"""Run the whole test suite and list every check that did not run for lack of local data.

By default in strict mode (`NS4_REQUIRE_IMAGES=1`): a skip is a failure, so exit code 0 means
no gated check reported a skip (opt-in checks and `#[ignore]` tests are not run). `--allow-skips`
only counts them; on a machine without firmware that is the list of checks CI never runs.

It sets none of the data variables (`NS4_WAVE_TABLES`, `NS4_LLE_DIR`, `NS4_FACTORY_BACKUP`, ...):
export the ones you have first; each reason names what is missing. A test is counted once
however many of its checks were skipped. Only checks that report through `nord-testskip` or
`tools/testskip.py` are seen.

Usage: run_gated_tests.py [--allow-skips] [--only rust|python] [--report FILE]
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CARGO = ["cargo", "test", "--workspace", "--all-targets", "--all-features", "--no-fail-fast"]
LINE = re.compile(r"^SKIPPED: (?P<test>\S+) \((?P<at>[^)]*)\): (?P<reason>.*)$")
RESULT = re.compile(r"^test result: \w+\. (\d+) passed; (\d+) failed", re.MULTILINE)
FAILED = re.compile(
    r"^---- (\S+) stdout ----$(.*?)(?=^---- \S+ stdout ----$|^failures:$)", re.M | re.S
)
REQUIRED = "a check was skipped"


def rust_skips(log: str) -> dict[str, set[str]]:
    """{reason: {"test (file:line)"}} from the lines of `NS4_SKIP_LOG`."""
    found: dict[str, set[str]] = defaultdict(set)
    for line in log.splitlines():
        if m := LINE.match(line):
            found[m["reason"]].add(f"{m['test']} ({m['at']})")
    return found


def rust_outcome(output: str, code: int) -> list[str]:
    """Problems of a cargo run other than strict-mode skips."""
    problems = [f"failed: {name}" for name, body in FAILED.findall(output) if REQUIRED not in body]
    if not RESULT.search(output):
        problems.append("cargo test ran no test (build error?)")
    elif code != 0 and not problems and REQUIRED not in output:
        problems.append(f"cargo test exit code {code} without a test failure in its output")
    return problems


def python_outcome(junit: str) -> tuple[dict[str, set[str]], dict[str, set[str]], list[str]]:
    """(data skips, other skips, failures) of a pytest junit report."""
    data: dict[str, set[str]] = defaultdict(set)
    other: dict[str, set[str]] = defaultdict(set)
    failures = []
    for case in ET.fromstring(junit).iter("testcase"):
        name = f"{case.get('classname')}::{case.get('name')}"
        for child in case:
            message = child.get("message") or ""
            if REQUIRED in message:
                data[message.split("SKIPPED: ", 1)[-1]].add(name)
            elif child.tag in ("failure", "error"):
                failures.append(f"failed: {name}")
            elif child.tag == "skipped" and message.startswith("SKIPPED: "):
                data[message.removeprefix("SKIPPED: ")].add(name)
            elif child.tag == "skipped":
                other[message].add(name)
    return data, other, failures


def tests_in(groups: dict[str, set[str]]) -> set[str]:
    """The distinct tests of the groups: a Rust entry ends in `:line)`, one test has several."""
    return {re.sub(r":\d+\)$", ")", n) for names in groups.values() for n in names}


def summary(title: str, groups: dict[str, set[str]]) -> list[str]:
    tests = tests_in(groups)
    out = [f"## {title}: {len(tests)} test(s)", ""]
    for reason, names in sorted(groups.items(), key=lambda kv: (-len(kv[1]), kv[0])):
        out.append(f"### {len(names)}: {reason}")
        out += [f"- {n}" for n in sorted(names)]
        out.append("")
    return out


def run_rust(env: dict[str, str], tmp: Path) -> tuple[dict[str, set[str]], list[str]]:
    log = tmp / "skips.log"
    log.touch()
    print("running", " ".join(CARGO), flush=True)
    done = subprocess.run(
        CARGO,
        cwd=ROOT,
        env={**env, "NS4_SKIP_LOG": str(log)},
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        encoding="utf-8",
        errors="replace",
    )
    problems = rust_outcome(done.stdout, done.returncode)
    if problems:
        print(done.stdout[-20000:])
    return rust_skips(log.read_text(encoding="utf-8")), problems


def run_python(
    env: dict[str, str], tmp: Path
) -> tuple[dict[str, set[str]], dict[str, set[str]], list[str]]:
    junit = tmp / "pytest.xml"
    cmd = [sys.executable, "-m", "pytest", "-q", f"--junitxml={junit}"]
    print("running pytest", flush=True)
    done = subprocess.run(cmd, cwd=ROOT, env=env)
    if not junit.exists():
        return {}, {}, [f"pytest wrote no report (exit code {done.returncode})"]
    return python_outcome(junit.read_text(encoding="utf-8"))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--allow-skips", action="store_true", help="count skips, do not fail on them")
    ap.add_argument("--only", choices=["rust", "python"])
    ap.add_argument("--report", type=Path, help="also write the list to this file")
    args = ap.parse_args(argv)

    env = dict(os.environ)
    env["NS4_REQUIRE_IMAGES"] = "0" if args.allow_skips else "1"
    rust: dict[str, set[str]] = {}
    python: dict[str, set[str]] = {}
    other: dict[str, set[str]] = {}
    problems: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        if args.only != "python":
            rust, problems = run_rust(env, Path(tmp))
        if args.only != "rust":
            python, other, failed = run_python(env, Path(tmp))
            problems += failed

    text = summary("Rust tests with a skipped check", rust)
    text += summary("Python tests with a skipped check", python)
    text += summary("Python tests skipped for other reasons", other)
    skipped = len(tests_in(rust)) + len(tests_in(python))
    text += [f"Checks not run for lack of local data: {skipped} test(s)."]
    text += [f"Failures: {len(problems)}"] + [f"- {p}" for p in problems]
    report = "\n".join(text) + "\n"
    print(report)
    if args.report:
        args.report.write_text(report, encoding="utf-8")
    return 1 if problems or (skipped and not args.allow_skips) else 0


if __name__ == "__main__":
    sys.exit(main())
