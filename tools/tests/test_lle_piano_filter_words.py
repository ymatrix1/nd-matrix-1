from __future__ import annotations

import re
import sys
from pathlib import Path

sys.path.insert(0, "tools")
import lle_piano_filter_words as words  # noqa: E402

FILTER = Path("crates/nord-core/src/piano/timbre_filter/mod.rs")


def test_the_mode_map_is_the_cores() -> None:
    assert [words.core_mode(1, raw) for raw in range(4)] == [0, 0x10, 0x11, 0x12]
    assert [words.core_mode(2, raw) for raw in range(6)] == [0, 0x13, 0x14, 0x15, 0x16, 0x17]
    assert (words.core_mode(5, 1), words.core_mode(6, 2)) == (0x19, 0x11)
    assert words.core_mode(4, 6) == 0xC
    listed = re.search(r"CLAV_MODES: \[u8; 8\] = \[([^\]]+)\]", FILTER.read_text()).group(1)
    assert tuple(int(x, 16) for x in listed.split(",")) == words.CLAV_MODES


def test_a_block_is_judged_against_its_row_and_byte() -> None:
    rows = [tuple([mode] * words.ROW_WORDS) for mode in range(words.MODES)]
    block = list(words.SECTION0[1]) + [0x12] * words.ROW_WORDS
    got = words.judge(block, rows, 1, 1, 3)
    assert (got["section0_equal"], got["timbre_equal"], got["firmware_modes"]) == (1, 1, "0x12")
    got = words.judge(block, rows, 1, 2, 2)
    assert (got["section0_equal"], got["timbre_equal"], got["core_mode"]) == (0, 0, "0x11")


def test_probe_lines_are_read_by_address() -> None:
    line = "probe smp:0xb2073+5: peak 1, first non-zero tick 0, last [3f800000 00000000]"
    assert words.probe_words("x\n" + line) == {0xB2073: [0x3F800000, 0]}
    assert words.probes(0)[0] == "smp:0xb2073:5"
    assert words.probes(1)[:2] == ["smp:0xb21c3:5", "smp:0xb21ca:5"]


def test_the_rom_rows_are_read_from_the_table_address() -> None:
    code = bytearray(words.ROW_TABLE + 4 * words.ROW_WORDS * words.MODES)
    code[words.ROW_TABLE + 4 * words.ROW_WORDS] = 7
    assert words.rom_rows(bytes(code))[1][0] == 7


def test_the_second_piano_is_judged_on_layer_b() -> None:
    decoded = {"piano": {"layer_a": {"timbre_raw": 3}, "layer_b": {"timbre_raw": 1}}}
    row = {"piano_layer": "A", "piano": "a.npno", "piano_second": "b.npno"}
    assert words.layers_of(row, decoded) == [(0, "a.npno", 3), (1, "b.npno", 1)]
    assert words.find_piano({"x": {"decoded": decoded}}) == decoded
