import csv
from pathlib import Path

import arm_program_fields as apf
import arm_program_kb_zone as akz


def test_default_fields_cover_all_seven_layers_and_global_flags():
    names = [f.name for f in akz.DEFAULT_FIELDS]
    assert names == [
        "organ_a_kb_zone",
        "organ_b_kb_zone",
        "piano_a_kb_zone",
        "piano_b_kb_zone",
        "synth_a_kb_zone",
        "synth_b_kb_zone",
        "synth_c_kb_zone",
        "cmp_global",
        "dly_global",
        "rvb_global",
    ]
    kb = [f for f in akz.DEFAULT_FIELDS if f.name.endswith("_kb_zone")]
    assert len({f.value for f in kb}) == 7
    assert all(0 <= f.value <= 11 and f.value != 5 for f in kb)


def test_patch_program_writes_non_overlapping_bits():
    blank = bytes(apf.HEADER + 820)
    patched = akz.patch_program(blank)
    payload = patched[apf.HEADER :]
    for f in akz.DEFAULT_FIELDS:
        assert akz.read_bits(payload, f.payload_bit, f.width) == f.value, f.name
    # Header bytes are untouched.
    assert patched[: apf.HEADER] == blank[: apf.HEADER]


def test_check_results_requires_exact_single_match():
    got = {f.name: [f.value] for f in akz.DEFAULT_FIELDS}
    got["cmp_global"] = []
    got["dly_global"] = [0, 1]
    rows = {r["field"]: r for r in akz.check_results(got)}
    assert rows["organ_a_kb_zone"]["match"] == 1
    assert rows["synth_c_kb_zone"]["match"] == 1
    assert rows["rvb_global"]["match"] == 1
    assert rows["cmp_global"]["match"] == 0
    assert rows["cmp_global"]["recalled_values"] == ""
    assert rows["dly_global"]["match"] == 0
    assert rows["dly_global"]["recalled_values"] == "0;1"


def test_edit_ids_match_firmware_table():
    root = Path(__file__).parents[2]
    with (root / "docs/research/arm-edit-params.csv").open(encoding="utf-8") as fh:
        by_id = {int(r["id"], 16): r for r in csv.DictReader(fh)}
    groups = {"organ": "Org", "piano": "Pno", "synth": "Syn"}
    flags = {"cmp_global": "Cmp", "dly_global": "Dly", "rvb_global": "Rvb"}
    for f in akz.DEFAULT_FIELDS:
        row = by_id[f.edit_id]
        if f.kind == "any":
            assert row["name"] == f"Edt_Com_kEffects{flags[f.name]}Global", f.name
            assert (row["min"], row["max"], row["default"]) == ("0", "1", "0"), f.name
        else:
            assert row["name"] == f"Edt_{groups[f.kind]}_kKbZone", f.name
            assert (row["min"], row["max"], row["default"]) == ("0", "11", "5"), f.name


def test_layer_offsets_are_read_from_the_rust_table(tmp_path):
    rows = ", ".join(f"({i}, {i * 10}, {i + 2})" for i in range(1, 8))
    source = tmp_path / "kb_zone.rs"
    source.write_text(f"const FIELDS: [T; N] = [{rows}];", encoding="utf-8")
    layers = [f for f in akz.default_fields(source) if f.kind != "any"]
    assert [(f.section, f.block_bit, f.field_bit) for f in layers] == [
        (i, i * 10, i + 2) for i in range(1, 8)
    ]


def test_layer_bits_equal_the_recorded_recall():
    path = Path(__file__).parents[2] / "docs/research/data/kb-zone-recall.csv"
    with path.open(encoding="utf-8") as fh:
        recorded = {r["field"]: int(r["bit"]) for r in csv.DictReader(fh)}
    for f in akz.DEFAULT_FIELDS:
        assert recorded[f.name] == f.payload_bit, f.name
