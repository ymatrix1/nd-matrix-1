#!/usr/bin/env python3
"""Unit tests for `tools/lle_delay_loop_lag.py`."""

from __future__ import annotations

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import lle_delay_loop_lag as lag  # noqa: E402
import testskip  # noqa: E402


def _organ_trace() -> str:
    # Simulate pno1 stepping every tick except tick 302 (duplicate wr pointer)
    lines = []
    send_at = {
        322: (0.0, -0.143),
        347: (0.033, 0.0),
        370: (0.0, -0.006),
    }
    wr = 0x0800_C000 + 220
    for t in range(299, 375):
        if t != 302:
            wr += 2
        s0, s1 = send_at.get(t, (0.0, 0.0))
        lines.append(f"{t} dm pno1 0xb28b5: {wr:08x}")
        lines.append(f"{t} dm pno1 0xc011a: {lag.f2h(s0)} 00000000 {lag.f2h(s1)} 00000000")
    return "\n".join(lines)


def test_organ_echo_frames_deduplicates_stalled_ticks_and_finds_extra_lag() -> None:
    text = _organ_trace()
    # wr at t=299 is 222 (after step on t=299)
    wr0 = lag.organ_write_frame(text, 300)
    assert wr0 == 222
    hits = lag.organ_echo_frames(text)
    assert len(hits) == 3
    frames = [h[1] for h in hits]
    # All three echoes advance by 48 frames in the synthetic trace? Just check differences
    stats = lag.organ_loop_lag(wr0, frames)
    assert stats["first_gap"] == frames[0] - wr0
    assert stats["repeat_gaps"] == [frames[1] - frames[0], frames[2] - frames[1]]
    assert len(stats["extra_frames"]) == 2


def test_organ_loop_lag_reports_two_extra_frames() -> None:
    stats = lag.organ_loop_lag(220, [261, 304, 347, 390])
    assert stats["first_gap"] == 41
    assert stats["repeat_gaps"] == [43, 43, 43]
    assert stats["extra_frames"] == [2, 2, 2]


def test_synth_send_lag_blocks_detects_one_block_lag() -> None:
    z = lag.f2h(0.0)
    p = lag.f2h(0.25)
    out_line = f"500 dm fx1 0xc0458: {p} {p} {p} {p} {z} {z} {z} {z}"
    snd_line = f"500 dm fx1 0xc0480: {z} {z} {z} {z} {p} {p} {p} {p}"
    assert lag.synth_send_lag_blocks(f"{out_line}\n{snd_line}") == 1

    # No lag (same block) must report 0
    snd_same = f"500 dm fx1 0xc0480: {p} {p} {p} {p} {z} {z} {z} {z}"
    assert lag.synth_send_lag_blocks(f"{out_line}\n{snd_same}") == 0

    # Silent trace returns None
    assert lag.synth_send_lag_blocks("") is None


def test_live_lle_delay_loop_lag_skips_without_local_world() -> None:
    organ_dir = os.environ.get("NS4_LLE_ORGAN_DIR")
    synth_dir = os.environ.get("NS4_LLE_SYNTH_DIR")
    exe = os.environ.get("NS4_LLE_GOLDEN_EXE")
    if not (organ_dir and synth_dir and exe):
        testskip.skip("needs NS4_LLE_ORGAN_DIR, NS4_LLE_SYNTH_DIR and NS4_LLE_GOLDEN_EXE")
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        assert lag.main(["organ", "--dir", organ_dir, "--exe", exe, "--out", str(out)]) == 0
        assert lag.main(["synth", "--dir", synth_dir, "--exe", exe, "--out", str(out)]) == 0
