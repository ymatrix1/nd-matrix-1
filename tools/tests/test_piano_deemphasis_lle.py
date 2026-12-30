"""Unit tests for the pure helpers of `tools/piano_deemphasis_lle.py`."""

from __future__ import annotations

import subprocess
import wave
import zipfile
from pathlib import Path

import numpy as np
import piano_deemphasis_lle as pdl
import pytest

SAMPLE_STDOUT = (
    "  wwatch smp:0xb2073+5: 1 store sites\n"
    "    pc 0x1c05ea: 20 stores of 0xb2073..=0xb2077\n"
    "  probe smp:0xb2073+5: peak 1.000000, first non-zero tick 0, active ticks 3000, "
    "non-finite 0, last [3ebacd9f 00000000 3f229931 00000000 80000000]\n"
    "  probe smp:0xb20c7+5: peak 1.000000, first non-zero tick 0, active ticks 3000, "
    "non-finite 0, last [3ebacd9f 00000000 3f229931 00000000 80000000]\n"
)


def test_parse_probe_output_and_match_rows() -> None:
    probes, stores = pdl.parse_probe_output(SAMPLE_STDOUT)
    assert stores == [("0x1c05ea", 20)]
    assert pdl.probe_matches_row(probes, 1)
    assert not pdl.probe_matches_row(probes, 0)
    assert not pdl.probe_matches_row(probes, 2)
    assert not pdl.probe_matches_row({}, 1)


def test_band_metrics_zero_for_identical_signals() -> None:
    sr = 48000
    t = np.arange(sr // 2) / sr
    sig = 0.2 * np.sin(2 * np.pi * 440.0 * t) + 0.1 * np.sin(2 * np.pi * 3000.0 * t)
    m = pdl.band_metrics(sig, sr, sig, sr, 0, 9600)
    assert abs(m["level_db"]) < 1e-6
    assert abs(m["colour_db"]) < 1e-6
    assert abs(m["rmse_db"]) < 1e-6
    assert abs(m["lle_centroid_hz"] - m["nat_centroid_hz"]) < 1e-6


def test_band_metrics_detects_brighter_native() -> None:
    sr = 48000
    t = np.arange(sr // 2) / sr
    base = 0.2 * np.sin(2 * np.pi * 220.0 * t)
    lle = base + 0.05 * np.sin(2 * np.pi * 3500.0 * t)
    nat = base + 0.2 * np.sin(2 * np.pi * 3500.0 * t)
    m = pdl.band_metrics(lle, sr, nat, sr, 0, 9600)
    assert m["high_db"] > 5.0
    assert m["colour_db"] > 5.0
    assert m["nat_centroid_hz"] > m["lle_centroid_hz"]


def test_cli_parser_accepts_probe_and_compare() -> None:
    ap = pdl.build_parser()
    ns = ap.parse_args(
        ["compare", "--backup", "b", "--lle-dir", "l", "--bin-dir", "t", "--work", "w"]
    )
    assert ns.cmd == "compare"
    assert ns.off_flag == ""
    assert ns.on_flag == "--firmware-piano-deemphasis"


def _write_wav(path: Path, freq: float = 440.0, sr: int = 48000, n: int = 24000) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    t = np.arange(n) / sr
    pcm = (np.clip(0.2 * np.sin(2 * np.pi * freq * t), -1.0, 1.0) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(sr)
        w.writeframes(pcm.tobytes())


def test_compare_cache_invalidates_on_flags_and_binary_change(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    backup = tmp_path / "bk.ns4b"
    with zipfile.ZipFile(backup, "w") as bk:
        for _, prog, npno, row in pdl.DEFAULT_CASES:
            bk.writestr(prog, b"\x00" * 64)
            data = bytearray(0xC0)
            data[0xB5] = row
            bk.writestr(npno, bytes(data))

    lle_dir = tmp_path / "lle"
    for chip in ("PNO", "ORG", "FX", "SMP"):
        (lle_dir / chip).mkdir(parents=True)
    (lle_dir / "arm").mkdir(parents=True)
    (lle_dir / "arm" / "bank0_CODE.bin").write_bytes(b"code")
    (lle_dir / "arm" / "eeprom.bin").write_bytes(b"eeprom")
    monkeypatch.setattr(pdl.mpe, "make_image", lambda eeprom, prog, slug: eeprom)

    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    lle_exe = bin_dir / "lle_engine_run"
    nat_exe = bin_dir / "lle_census_native"
    lle_exe.write_bytes(b"lle-v1")
    nat_exe.write_bytes(b"nat-v1")
    work = tmp_path / "work"

    calls: list[list[str]] = []

    def fake_run(cmd: list[str], **_: object) -> subprocess.CompletedProcess[str]:
        calls.append(cmd)
        if cmd[0] == str(lle_exe):
            out = Path(cmd[cmd.index("--wav") + 1])
            _write_wav(out, 440.0)
        else:
            out_dir = Path(cmd[2])
            for _, prog, _, _ in pdl.DEFAULT_CASES:
                if prog.endswith("Classic Wah Clav.ns4p"):
                    continue
                bank, name = prog.split("/")[1], prog.split("/")[2][:-5]
                stem = f"{bank}__{name}".replace(" ", "_")
                _write_wav(out_dir / f"{stem}_dry.wav", 440.0)
        return subprocess.CompletedProcess(cmd, 0, "", "")

    monkeypatch.setattr(pdl.subprocess, "run", fake_run)

    ap = pdl.build_parser()
    base = [
        "compare",
        "--backup",
        str(backup),
        "--lle-dir",
        str(lle_dir),
        "--bin-dir",
        str(bin_dir),
        "--work",
        str(work),
        "--velocities",
        "80",
        "--jobs",
        "1",
    ]

    # First run: 5 LLE + 2 native = 7 calls.
    assert pdl.cmd_compare(ap.parse_args(base)) == 0
    assert len(calls) == 7

    # Same flags and same binaries: all cached, 0 new calls.
    calls.clear()
    assert pdl.cmd_compare(ap.parse_args(base)) == 0
    assert len(calls) == 0

    # Changing --on-flag re-renders only native "on" (1 call).
    calls.clear()
    assert (
        pdl.cmd_compare(
            ap.parse_args(
                [*base, "--on-flag", "--firmware-piano-timbre --firmware-piano-deemphasis"]
            )
        )
        == 0
    )
    assert len(calls) == 1
    assert calls[0][0] == str(nat_exe)
    assert "--firmware-piano-timbre" in calls[0]

    # Rebuilding the native binary re-renders native "off" and "on" (2 calls).
    calls.clear()
    nat_exe.write_bytes(b"nat-v2")
    assert (
        pdl.cmd_compare(
            ap.parse_args(
                [*base, "--on-flag", "--firmware-piano-timbre --firmware-piano-deemphasis"]
            )
        )
        == 0
    )
    assert len(calls) == 2
    assert all(c[0] == str(nat_exe) for c in calls)

    # Rebuilding the LLE binary re-renders all 5 LLE jobs.
    calls.clear()
    lle_exe.write_bytes(b"lle-v2")
    assert (
        pdl.cmd_compare(
            ap.parse_args(
                [*base, "--on-flag", "--firmware-piano-timbre --firmware-piano-deemphasis"]
            )
        )
        == 0
    )
    assert len(calls) == 5
    assert all(c[0] == str(lle_exe) for c in calls)
