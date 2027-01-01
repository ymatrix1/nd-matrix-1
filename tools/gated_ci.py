#!/usr/bin/env python3
"""Run the firmware-gated tests on a public CI runner without printing anything vendor-derived.

Used by `.github/workflows/firmware-gated.yml`. It downloads the OS v1.66 update from the vendor
(`nord_os_urls.py`), checks the pinned SHA-256, unpacks it, builds the local images, runs the
Rust and Python suites and prints only test names, source locations and counts. Firmware code
from the update runs only inside the emulators of this repository, never natively. Test output can
hold firmware words (a failed `assert_eq!`), so it is captured and never printed or saved.
The factory bank is never downloaded, so checks that need it still skip.

    python -I tools/gated_ci.py fetch    # download, verify, unpack, build the images
    python -I tools/gated_ci.py run      # run the suites, print the redacted report
    python -I tools/gated_ci.py clean    # delete the update file and everything built from it
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from collections import Counter
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
if str(TOOLS) not in sys.path:  # `python -I` leaves the script's directory out
    sys.path.insert(0, str(TOOLS))

import nord_os_urls  # noqa: E402
import run_gated_tests as gated  # noqa: E402

VERSION = "1.66"
# VERIFIED: the zip of document id 1042, hashed on 2026-12-29 (`sha256sum`).
ZIP_SHA256 = "9bd70b26840d450ac3e5c5be6847bc0c8892401af1c97c99e8283f1ab80c511e"
# VERIFIED: the container inside the `.exe` (`docs/research/os-update-input.md`).
CONTAINER_AT, CONTAINER_LEN = 0x79CB30, 4_037_080
MAX_ZIP, MAX_EXE = 32 << 20, 64 << 20

WORK = ROOT / ".reference" / "gated-ci"
UNPACKED = ROOT / "target" / "fw_unpacked"
LLE = ROOT / "target" / "gated-lle"
DSP = ROOT / "target" / "gated-dsp"
BULK = ROOT / "target" / "gated-bulk"
PRU = ROOT / "target" / "pru0.bin"
# Everything `clean` removes: the download and every place a test or tool writes derived files.
VENDOR_PATHS = (WORK, UNPACKED, LLE, DSP, BULK, PRU)

# Its pinned hash was recorded without `NS4_WAVE_TABLES`, so it runs on its own without it.
ALONE = "bridge_off_is_byte_identical_to_the_path_without_it"

# Tests that fail here because their fixtures are made from factory bank programs (an EEPROM
# with a stored program, a `.nsmp4`), which this job never downloads
# (`docs/research/gated-tests-lle-2026-12-29.md` s2). They run and print as failed. The job is
# green when exactly these fail, and red when any other test fails, a test binary crashes, or one
# of these stops failing (then take it off this list: it may only shrink). D2036. The first two
# are also the open failures of bean `ns4-x6pn`; `ns4-gx7f` is the longer fix.
NEEDS_BANK = frozenset(
    {
        "applying_the_sty_struct_fills_the_parameter_block_the_senders_read",
        "sy_key_is_driven_once_the_sample_is_bound_and_the_stand_ins_run",
        "sy_key_plays_note_60_once_the_sample_stream_is_fed",
        "a_reverb_in_fx_core1_adds_a_tail_and_leaves_the_tone_chip_as_it_was",
        "the_arm_starts_its_pump_and_only_the_empty_pools_keep_the_stages_unwritten",
        "a_key_through_arm_dsp_and_the_fx_chain_gives_a_deterministic_non_silent_host_buffer",
        "the_uploaded_page_table_is_the_block_order_sorted_by_the_header_key",
        "the_sy_port_chains_read_the_bound_sample_and_no_chain_word_lands_in_a_slot_entry",
        "nothing_writes_a_pitch_entry_in_the_live_run",
        "without_the_entry_the_voice_is_a_dc_level",
    }
)

TEST_FAILED = re.compile(r"^test ([\w:]+)(?: - should panic)? \.\.\. FAILED$", re.M)
PANIC_AT = re.compile(
    r"^thread '([\w:]+)'(?: \(\d+\))? panicked at ((?:crates|tools)/[\w/.-]+\.rs:\d+):\d+", re.M
)
RERUN = re.compile(
    r"^error: test failed, to rerun pass `([\w .=-]+)`"
    r"(\n\nCaused by:)?",
    re.M,
)
# The line cargo prints before the output of each test binary.
TARGET_START = re.compile(r"^ +(?:Running|Doc-tests) ", re.M)
SKIP_AT = re.compile(r"\(([\w/.-]+\.rs:\d+)\)$")


def fail(message: str) -> None:
    raise SystemExit(f"gated_ci: {message}")


def verify(path: Path, expected: str = ZIP_SHA256) -> None:
    found = hashlib.sha256(path.read_bytes()).hexdigest()
    if found != expected:
        path.unlink()
        fail(f"SHA-256 of the download is {found}, pinned {expected}; nothing was unpacked")


def download(dest: Path) -> None:
    """`curl`, as `AGENTS.md` does it: the vendor host answers 403 to `urllib`."""
    url = nord_os_urls.url(VERSION)
    assert url and url.startswith("https://")
    quiet(
        ["curl", "-sSfL", "--retry", "3", "--max-time", "300", "--proto", "=https",
         "--proto-redir", "=https", "--max-filesize", str(MAX_ZIP), "-o", dest, url],
        "download of the update file",
    )  # fmt: skip


def unpack(archive: Path, out: Path) -> Path:
    """The one `.exe` of the zip, written under a fixed name into the new directory `out`."""
    out.mkdir(parents=True, exist_ok=False)
    name = nord_os_urls.file_name(VERSION, "exe")
    with zipfile.ZipFile(archive) as z:
        if z.namelist() != [name] or z.getinfo(name).file_size > MAX_EXE:
            fail("the zip does not hold exactly the expected updater")
        exe = out / name
        exe.write_bytes(z.read(name))
    return exe


def quiet(args: list[str | Path], what: str) -> None:
    """Run a step that reads vendor data. Its output is dropped; only the step name is told."""
    done = subprocess.run([str(a) for a in args], cwd=ROOT, capture_output=True)
    if done.returncode != 0:
        fail(f"{what} failed with exit code {done.returncode} (output withheld)")


def tool(name: str, *args: str | Path) -> None:
    quiet([sys.executable, TOOLS / name, *args], name)


def fetch() -> None:
    for path in VENDOR_PATHS:
        if path.exists():
            fail(f"{path.relative_to(ROOT)} exists already; run `clean` first")
    WORK.mkdir(parents=True)
    archive = WORK / "update.zip"
    download(archive)
    verify(archive)
    exe = unpack(archive, WORK / "exe")
    container = WORK / "container.bin"
    container.write_bytes(exe.read_bytes()[CONTAINER_AT : CONTAINER_AT + CONTAINER_LEN])
    quiet(
        ["cargo", "run", "--release", "-q", "-p", "nord-core", "--bin", "ns4", "--",
         "inspect", container, "--verify", "--unpack", UNPACKED],
        "ns4 inspect",
    )  # fmt: skip
    build_images()
    print(f"OS v{VERSION} update verified and unpacked; images built")


def build_images() -> None:
    """The `NS4_LLE_DIR` layout (`crates/nord-lle/src/load/mod.rs`) from the update file alone."""
    code, sram = UNPACKED / "bank0_CODE.bin", UNPACKED / "bank0_SRAM.bin"
    tool("ns4_dsp_images.py", code, "--out", DSP)
    (LLE / "arm").mkdir(parents=True)
    for image in (code, sram):
        shutil.copy(image, LLE / "arm" / image.name)
    for index, chip in enumerate(("FX", "PNO", "ORG")):
        tool("ns4_dsp_ldr.py", DSP / f"dsp_image_{index}_{chip}.bin", "--sram", LLE / chip)
    for index, name, chip in ((3, "SY1SY2", "SY"), (4, "SMP", "SMP")):
        (LLE / chip).mkdir()
        raw = DSP / f"dsp_image_{index}_{name}.bin"
        tool("ns4_dsp_raw.py", raw, "--sram", LLE / chip / "core1_sram.bin")
    for name in ("eeprom.bin", "eeprom-blank.bin"):
        tool("make_program_eeprom.py", "-", "-", LLE / "arm" / name)
    tool("pru_delay.py", "extract", code, sram, "--out", PRU)
    tool("arm_bulk_tables.py", "capture", code, sram, "--out", BULK)
    for dest in (LLE, LLE / "arm"):
        shutil.copy(BULK / "boot_log.jsonl", dest / "boot_log.jsonl")


def test_env(base: dict[str, str]) -> dict[str, str]:
    """The data variables of the run. A test process gets no GitHub command file to write to."""
    env = {k: v for k, v in base.items() if not k.startswith("GITHUB_")}
    exe = WORK / "exe" / nord_os_urls.file_name(VERSION, "exe")
    code, sram = UNPACKED / "bank0_CODE.bin", UNPACKED / "bank0_SRAM.bin"
    org = LLE / "ORG" / "core2_sram.bin"
    data = {
        "NS4_OS_UPDATE_166": exe,
        "NS4_WAVE_TABLES": exe,
        "NS4_ARM_CODE": code,
        "NS4_ARM_SRAM": sram,
        "NS4_ARM_CODE_166": code,
        "NS4_ARM_SRAM_166": sram,
        "NS4_ARM_EEPROM": LLE / "arm" / "eeprom.bin",
        "NS4_LLE_DIR": LLE,
        "NORD_UOP_FW": LLE,
        "NS4_PRU0": PRU,
        "NORD_SHARC_ORG_IMAGE": org,
        "NS4_ORG_IMAGE": org,
    }
    env.update({k: str(v) for k, v in data.items()})
    env["NS4_REQUIRE_IMAGES"] = "0"
    return env


def target_problems(output: str) -> list[str]:
    """Failed test binaries whose failure the test names do not fully tell.

    Cargo adds `Caused by:` when a binary died (signal, abort, odd exit code). A binary that
    printed no `test result:`, or counts more failures than names were read, is listed too.
    """
    problems = []
    if output.count("\nerror: test failed") > len(RERUN.findall(output)):
        problems.append("a test binary failed and its name could not be read")
    start = 0
    for m in RERUN.finditer(output):
        own = output[start : m.start()]
        start = m.end()
        if runs := list(TARGET_START.finditer(own)):
            own = own[runs[-1].end() :]
        results = gated.RESULT.findall(own)
        if m[2] or not results:
            problems.append(f"test binary crashed: {m[1]}")
        elif int(results[-1][1]) > len(TEST_FAILED.findall(own)):
            problems.append(f"test binary failed, names not read: {m[1]}")
    return problems


def rust_failures(output: str, code: int) -> list[str]:
    """Failed tests and crashed binaries, with the source line that panicked and nothing else."""
    where = dict(PANIC_AT.findall(output))
    failed = sorted(set(TEST_FAILED.findall(output)))
    problems = [f"{name} ({where.get(name, 'location not found')})" for name in failed]
    problems += target_problems(output)
    if code not in (0, 101) or (code != 0 and not problems):
        problems.append(f"cargo test exit code {code} (output withheld)")
    if code == 0 and not gated.RESULT.search(output):
        problems.append("cargo test ran no test")
    return problems


def cargo(args: list[str], env: dict[str, str]) -> tuple[int, str]:
    # Colour codes would hide the `error:` lines from `RERUN`.
    env = {**env, "CARGO_TERM_COLOR": "never"}
    done = subprocess.run(
        args, cwd=ROOT, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        encoding="utf-8", errors="replace",
    )  # fmt: skip
    return done.returncode, done.stdout


def run_rust(env: dict[str, str], tmp: Path) -> tuple[int, dict[str, set[str]], list[str]]:
    log = tmp / "skips.log"
    log.touch()
    env = {**env, "NS4_SKIP_LOG": str(log)}
    code, out = cargo([*gated.CARGO, "--", "--skip", ALONE], env)
    passed = sum(int(p) for p, _ in gated.RESULT.findall(out))
    problems = rust_failures(out, code)
    env.pop("NS4_WAVE_TABLES")
    code, out = cargo(
        ["cargo", "test", "-p", "nord-plugin", "--all-features", "--test", "lle_bridge",
         "--", "--exact", ALONE],
        env,
    )  # fmt: skip
    alone = sum(int(p) for p, _ in gated.RESULT.findall(out))
    problems += rust_failures(out, code)
    if code == 0 and alone != 1:
        problems.append(f"{ALONE} did not run")
    return passed + alone, gated.rust_skips(log.read_text(encoding="utf-8")), problems


def run_python(env: dict[str, str], tmp: Path) -> tuple[int, int, list[str]]:
    """(passed, skipped, failures) of pytest; parameters are cut from the names."""
    junit = tmp / "pytest.xml"
    cmd = [sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", f"--junitxml={junit}"]
    code = subprocess.run(cmd, cwd=ROOT, env=env, capture_output=True).returncode
    if not junit.exists():
        return 0, 0, ["pytest wrote no report"]
    text = junit.read_text(encoding="utf-8")
    data, other, failures = gated.python_outcome(text)
    skipped = len(gated.tests_in(data)) + len(gated.tests_in(other))
    total = text.count("<testcase ")
    names = sorted({f.split("[", 1)[0] for f in failures})
    if code not in (0, 1) or (code == 1 and not names):
        names.append(f"pytest exit code {code} (output withheld)")
    return total - skipped - len(failures), skipped, names


def verdict(rust_problems: list[str], py_problems: list[str]) -> tuple[list, list, list]:
    """(expected failures, other failures, listed tests that did not fail)."""
    expected = [p for p in rust_problems if p.split(" ", 1)[0] in NEEDS_BANK]
    other = [p for p in rust_problems if p not in expected] + py_problems
    missing = sorted(NEEDS_BANK - {p.split(" ", 1)[0] for p in expected})
    return expected, other, missing


def report(
    rust_passed: int,
    skips: dict[str, set[str]],
    rust_problems: list[str],
    python: tuple[int, int, list[str]],
) -> str:
    """Counts, test names and source lines. Skip reasons stay in the source at those lines."""
    entries = {name for names in skips.values() for name in names}
    places = Counter(m[1] for name in entries if (m := SKIP_AT.search(name)))
    py_passed, py_skipped, py_problems = python
    expected, other, missing = verdict(rust_problems, py_problems)
    lines = [
        "## Firmware-gated tests (OS v1.66 update only, no factory bank)",
        "",
        "| Suite | Passed | Failed | Skipped |",
        "|---|---:|---:|---:|",
        f"| Rust | {rust_passed} | {len(rust_problems)} | {len(gated.tests_in(skips))} |",
        f"| Python | {py_passed} | {len(py_problems)} | {py_skipped} |",
        "",
        "Rust tests with a skipped check count as passed above too.",
        "",
        "### Failures",
        "",
        *([f"- {p}" for p in other] or ["none"]),
        "",
        "### Failures of tests that need factory bank fixtures (expected, still failures)",
        "",
        *([f"- {p}" for p in expected] or ["none"]),
        "",
        "### Listed tests that did not fail (take them off `NEEDS_BANK`, or find why not run)",
        "",
        *([f"- {name}" for name in missing] or ["none"]),
        "",
        "### Where Rust checks were skipped",
        "",
        *[f"- {place}: {n}" for place, n in sorted(places.items())],
    ]
    return "\n".join(lines) + "\n"


def run() -> int:
    env = test_env(dict(os.environ))
    if not Path(env["NS4_OS_UPDATE_166"]).is_file():
        fail("run `fetch` first")
    with tempfile.TemporaryDirectory() as tmp:
        rust_passed, skips, rust_problems = run_rust(env, Path(tmp))
        python = run_python(env, Path(tmp))
    text = report(rust_passed, skips, rust_problems, python)
    print(text)
    if summary := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as f:
            f.write(text)
    _, other, missing = verdict(rust_problems, python[2])
    return 1 if other or missing else 0


def clean() -> None:
    for path in VENDOR_PATHS:
        if path.is_dir():
            shutil.rmtree(path)
        else:
            path.unlink(missing_ok=True)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("command", choices=["fetch", "run", "clean"])
    command = ap.parse_args(argv).command
    if command == "run":
        return run()
    fetch() if command == "fetch" else clean()
    return 0


if __name__ == "__main__":
    sys.exit(main())
