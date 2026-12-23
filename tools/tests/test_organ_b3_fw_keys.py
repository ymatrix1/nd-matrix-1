"""Tests for tools/organ_b3_fw_keys.py (no ARM needed)."""

from __future__ import annotations

from pathlib import Path

import organ_b3_fw_keys as k
import pytest


def test_footage_of_names_the_single_drawbar() -> None:
    assert k.footage_of("008000000") == 2
    assert k.footage_of("000000008") == 8
    with pytest.raises(ValueError):
        k.footage_of("888000000")


def run(j: int) -> list[tuple[int, int, int, str]]:
    return [(60, 0, 0, f"0x0{j}"), (60, 1, 10 + j, f"0x1{j}"), (60, 2, 36, "0xaa")]


def test_merge_keeps_footage_rows_and_one_percussion_row_set() -> None:
    lines = k.merge({j: run(j) for j in range(9)})
    assert lines[0] == "key,footage,window,index,delta_bits"
    assert "60,3,1,13,0x13" in lines and "60,0,0,0,0x00" in lines
    assert lines[-1] == "60,9,2,36,0xaa"
    assert sum(ln.startswith("60,9,") for ln in lines) == 1


def test_merge_rejects_missing_footages_and_differing_window_two() -> None:
    with pytest.raises(ValueError):
        k.merge({0: run(0)})
    runs = {j: run(j) for j in range(9)}
    runs[4] = [(60, 2, 36, "0xbb")]
    with pytest.raises(ValueError):
        k.merge(runs)


def test_positions_drops_the_values_and_the_step_rows() -> None:
    lines = k.positions(k.merge({j: run(j) for j in range(9)}))
    assert lines[0] == "key,footage,window,index"
    assert "60,3,1,13" in lines and "60,9,2,36" in lines
    assert not any(",0x" in ln or ln.split(",")[2] == "0" for ln in lines[1:])


def test_the_committed_b3_table_holds_positions_only() -> None:
    path = Path(__file__).parents[2] / "docs/research/data/b3-fw-keys.csv"
    lines = path.read_text().splitlines()
    assert lines[0] == "key,footage,window,index"
    assert all(len(ln.split(",")) == 4 and "0x" not in ln for ln in lines[1:])


def test_build_writes_positions_when_asked(tmp_path: Path) -> None:
    paths = []
    for j in range(9):
        drawbars = "".join("8" if i == j else "0" for i in range(9))
        paths.append(tmp_path / f"state-{drawbars}.csv")
        rows = [f"{key},{w},{i},{b}" for key, w, i, b in run(j)]
        paths[-1].write_text("\n".join(["key,window,index,delta_bits", *rows]) + "\n")
    out = tmp_path / "out.csv"
    assert k.main(["build", "--positions", str(out), *map(str, paths)]) == 0
    assert out.read_text().splitlines()[0] == "key,footage,window,index"
