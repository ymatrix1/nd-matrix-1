"""Tests for tools/check_measured_clock.py."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import check_measured_clock as cmc

ROOT = Path(__file__).resolve().parents[2]


def test_env_decay_tau_matches_one_over_ln100() -> None:
    measured_rs = (ROOT / "crates/nord-core/src/synth/measured.rs").read_text(encoding="utf-8")
    res = cmc.check_env_decay_tau(measured_rs)
    assert res["ok"] is True
    assert abs(float(res["err"])) < 1e-4
    assert len(res["lle_errs"]) == 2


def test_clocks_per_beat_matches_fw_ratio() -> None:
    midi_clock_rs = (ROOT / "crates/nord-core/src/midi_clock.rs").read_text(encoding="utf-8")
    fw_rs = (ROOT / "crates/nord-core/src/midi_clock/fw.rs").read_text(encoding="utf-8")
    res = cmc.check_clocks_per_beat(midi_clock_rs, fw_rs)
    assert res["ok"] is True
    assert res["measured"] == 24.0
    assert res["fw"] == 24.0


def test_timing_clock_table_synthetic_pass_and_fail() -> None:
    entries_ok = [
        0xC008D998,  # 0xF8 Timing Clock
        0xC008D568,  # 0xF9 undefined (no-op)
        0xC008D978,  # 0xFA Start
        0xC008D958,  # 0xFB Continue
        0xC008D938,  # 0xFC Stop
        0xC008D568,  # 0xFD undefined (no-op)
        0xC008D918,  # 0xFE Active Sensing
        0xC008D8F8,  # 0xFF System Reset
    ]
    blob_ok = struct.pack("<8I", *entries_ok)
    rs = (ROOT / "crates/nord-core/src/midi_clock.rs").read_text(encoding="utf-8")
    res_ok = cmc.check_timing_clock_table(blob_ok, rs, table_off=0)
    assert res_ok["ok"] is True
    assert res_ok["noop_same"] is True

    entries_bad = list(entries_ok)
    entries_bad[0] = entries_bad[1]
    blob_bad = struct.pack("<8I", *entries_bad)
    assert cmc.check_timing_clock_table(blob_bad, rs, table_off=0)["ok"] is False

    # The byte comes from the Rust constant: the no-op slot 0xF9 must fail.
    decl = "const TIMING_CLOCK: u8 = 0xF8;"
    assert decl in rs
    mutated = rs.replace(decl, "const TIMING_CLOCK: u8 = 0xF9;")
    assert cmc.check_timing_clock_table(blob_ok, mutated, table_off=0)["ok"] is False


def test_divergences_are_reported_accurately() -> None:
    measured_rs = (ROOT / "crates/nord-core/src/synth/measured.rs").read_text(encoding="utf-8")
    fw_vibrato_rs = (ROOT / "crates/nord-core/src/synth/fw_vibrato.rs").read_text(encoding="utf-8")
    fw_cutoff_env_rs = (ROOT / "crates/nord-core/src/synth/fw_cutoff_env.rs").read_text(
        encoding="utf-8"
    )
    synth_tables_rs = (ROOT / "crates/nord-core/src/synth_tables.rs").read_text(encoding="utf-8")
    cutoff_csv = ROOT / "docs/research/data/synth-cutoff-terms-oracle.csv"

    divs = {
        d["name"]: d
        for d in cmc.check_divergences(
            measured_rs, fw_vibrato_rs, fw_cutoff_env_rs, synth_tables_rs, cutoff_csv
        )
    }
    assert abs(float(divs["VIBRATO_DEPTH_SCALE_MEASURED"]["diff_cents"]) + 1.69875) < 1e-3
    assert divs["FILTER_ENV_OCTAVES_MEASURED"]["oracle_env_rows"] == 6
    assert float(divs["FILTER_ENV_OCTAVES_MEASURED"]["oracle_max_err_st"]) < 0.01
    assert abs(float(divs["FILTER_ENV_OCTAVES_MEASURED"]["diff_oct"]) + 4.3833) < 1e-3
    assert abs(float(divs["OSC_ENV_PITCH_OCTAVES_MEASURED"]["diff_at_55_st"]) - 0.6827) < 1e-2
