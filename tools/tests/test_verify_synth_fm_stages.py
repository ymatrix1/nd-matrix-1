"""Unit tests for tools/verify_synth_fm_stages.py (synthetic buffers + committed CSV)."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import verify_synth_fm_stages as v  # noqa: E402


def test_check_f_sy_matches_exact_literal() -> None:
    buf = bytearray(v.F_SY_OFFSET + 4)
    struct.pack_into("<f", buf, v.F_SY_OFFSET, v.F_SY_EXPECTED)
    res = v.check_f_sy(bytes(buf))
    assert res["ok"] is True
    assert res["error"] == 0.0
    assert res["word"] == 0x47298A58


def test_check_pitch_words_accepts_synthetic_sram() -> None:
    sram = bytearray((v.DM_PITCH_FIELD + 1) * 4)
    struct.pack_into("<I", sram, v.DM_PITCH_TABLE * 4, v.MIDI_60_ADDR)
    struct.pack_into("<I", sram, v.DM_W_CLIP * 4, v.W_CLIP_EXPECTED)
    struct.pack_into("<I", sram, v.DM_PITCH_FIELD * 4, (9 << 6) | 23)
    for k in range(-24, 25):
        val = (440.0 * 2.0 ** ((60.0 + k / 2.0 - 69.0) / 12.0)) / v.F_SY_EXPECTED
        struct.pack_into("<f", sram, (v.MIDI_60_ADDR + k) * 4, val)
    res = v.check_pitch_words(bytes(sram))
    assert res["ok"] is True
    assert res["w_per_semitone"] == 1 << 24
    assert res["max_step_err"] < 1e-6
    assert res["max_rel_err"] < 1e-6


def test_check_csv_against_committed_p_words() -> None:
    res = v.check_csv(v.load_p_words(v.DEFAULT_CSV))
    assert res["fm_p5_absent"] is True
    assert res["super0_ok"] is True
    assert res["super0_sum_err"] <= 1e-6
    assert res["multi_all_divergent"] is True
