import re
from pathlib import Path

import arm_program_arp_fields as a
import ns4_synth_fields as sf


def test_every_field_has_a_unique_edit_id():
    table = a.edit_table()
    assert {f.name for f in a.ARP_FIELDS} == set(table)
    assert table["mode"] == (0x10B, 0, 2)
    assert table["kb_sync"] == (0x10E, 0, 1)
    assert table["range"] == (0x10F, 0, 127)
    assert table["direction"] == (0x110, 0, 3)
    assert table["zigzag"] == (0x111, 0, 1)
    assert table["mst_clk"] == (0x112, 0, 1)
    assert len({edit for edit, _, _ in table.values()}) == len(table)


def test_plan_stays_inside_range_and_width():
    table = a.edit_table()
    for variant in range(3):
        for (_, name), value in a.plan(table, variant).items():
            field = a.BY_FIELD[name]
            _, low, high = table[name]
            assert low <= value <= high, name
            assert 0 <= value < 1 << field.width


def test_patch_writes_expected_layer_bits_and_preserves_neighbors():
    table = a.edit_table()
    values = a.plan(table, 1)
    blank = bytes(sf.NS4P_SYNTH_OFFSET + sf.SYNTH_PAYLOAD_LEN)
    patched = a.patch(blank, values)
    bits = sf.to_bits(sf.synth_payload_from_ns4p(patched))
    for layer, base in enumerate(sf.LAYER_BASES):
        for field in a.ARP_FIELDS:
            start = base + field.offset
            got = int(bits[start : start + field.width], 2)
            assert got == values[layer, field.name], (layer, field.name)
        # Adjacent fields (run=135, ptn_enable=138, rate=175) stay untouched.
        for neighbor in (135, 138, 175):
            assert bits[base + neighbor] == "0", (layer, neighbor)


def test_no_two_fields_share_a_value_pattern():
    table = a.edit_table()
    plans = [a.plan(table, v) for v in range(3)]
    patterns = {
        f.name: tuple(p[layer, f.name] for p in plans for layer in range(3)) for f in a.ARP_FIELDS
    }
    assert all(len(set(v)) > 1 for v in patterns.values())
    assert len(set(patterns.values())) == len(patterns)


def test_report_passes_when_every_value_matches(tmp_path):
    out = tmp_path / "ok.csv"
    rows = [(0, 0, "mode", 2, [2, 2]), (1, 2, "range", 73, [73])]
    assert a.report(out, rows) == 0
    lines = out.read_text().splitlines()
    assert lines[0] == "variant,layer,field,written,recalled,match"
    assert [line.split(",")[-1] for line in lines[1:]] == ["1", "1"]


def test_report_fails_on_mismatch_and_writes_all_rows(tmp_path, capsys):
    out = tmp_path / "bad.csv"
    rows = [
        (0, 0, "mode", 2, [1]),
        (0, 1, "kb_sync", 1, []),
        (1, 2, "direction", 3, [2, 3]),
        (1, 2, "zigzag", 1, [1]),
    ]
    assert a.report(out, rows) == 1
    lines = out.read_text().splitlines()[1:]
    assert [line.split(",")[-1] for line in lines] == ["0", "0", "0", "1"]
    assert "3 values differ" in capsys.readouterr().err


def test_arp_offsets_and_widths_match_the_rust_decoder():
    source = Path(__file__).parents[2] / "crates/nord-core/src/cbin/synth_arp.rs"
    text = source.read_text(encoding="utf-8")
    bits = dict(re.findall(r"^const (\w+)_BIT: usize = (\d+);", text, re.M))
    read = text.split("fn read(", 1)[1].split("fn read_range_morph", 1)[0]
    decoded = {}
    for const, field, call, width in re.findall(
        r"layer_base \+ (\w+)_BIT\)\?;\s*let (\w+) = r\.read_(bool|bits)\((\d*)\)", read
    ):
        decoded[field] = (int(bits[const]), 1 if call == "bool" else int(width))
    assert decoded == {f.name: (f.offset, f.width) for f in a.ARP_FIELDS}
