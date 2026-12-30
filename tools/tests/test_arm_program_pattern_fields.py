import arm_program_pattern_fields as a
import ns4_arp_patterns as ap
import ns4_synth_fields as sf


def test_every_field_has_a_unique_edit_id():
    table = a.edit_table()
    assert {f.name for f in a.ALL_FIELDS} == set(table)
    assert table["enabled"][0] == 0x10C
    assert table["steps"][0] == 0x116
    assert table["accent"][0] == 0x117
    assert table["gate"][0] == 0x118
    assert table["pan"][0] == 0x119
    assert len({edit for edit, _, _ in table.values()}) == len(table)


def test_plan_stays_inside_range_and_width():
    table = a.edit_table()
    for variant in range(3):
        for (_, name), value in a.plan(table, variant).items():
            field = a.BY_FIELD[name]
            _, low, high = table[name]
            assert 0 <= value < 1 << field.width, name
            assert low <= a.expected(name, value) <= high, name
            if name in a.WORD_STEP_MAX:
                step_max = a.WORD_STEP_MAX[name]
                for step in range(16):
                    assert 0 <= ((value >> (2 * step)) & 3) <= step_max, (name, step)


def test_patch_writes_what_ns4_arp_patterns_reads():
    table = a.edit_table()
    values = a.plan(table, 1)
    blank = bytes(sf.NS4P_SYNTH_OFFSET + sf.SYNTH_PAYLOAD_LEN)
    payload = sf.synth_payload_from_ns4p(a.patch(blank, values))
    bits = sf.to_bits(payload)
    for layer in range(3):
        base = sf.LAYER_BASES[layer]
        block = bits[base : base + 408]
        assert int(block[ap.PATTERN_ON], 2) == values[layer, "enabled"]
        assert ap._field(block, ap.LENGTH) == values[layer, "steps"]
        assert ap._field(block, ap.ACCENT) == values[layer, "accent"]
        assert ap._field(block, ap.GATE) == values[layer, "gate"]
        assert ap._field(block, ap.PAN) == values[layer, "pan"]


def test_no_two_fields_share_a_value_pattern():
    table = a.edit_table()
    plans = [a.plan(table, v) for v in range(3)]
    patterns = {
        f.name: tuple(p[layer, f.name] for p in plans for layer in range(3)) for f in a.ALL_FIELDS
    }
    assert all(len(set(v)) > 1 for v in patterns.values())
    assert len(set(patterns.values())) == len(patterns)


def test_report_passes_when_every_value_comes_back(tmp_path):
    out = tmp_path / "ok.csv"
    rows = [
        (0, "enabled", 1, [1, 1]),
        (1, "steps", 6, [7]),
        (2, "gate", 0xC0000001, [-1073741823]),
    ]
    assert a.report(out, 0, rows) == 0
    assert [line.split(",")[-1] for line in out.read_text().splitlines()[1:]] == ["1", "1", "1"]


def test_report_fails_on_a_difference_and_still_writes_every_row(tmp_path, capsys):
    out = tmp_path / "bad.csv"
    rows = [
        (0, "steps", 6, [6]),
        (1, "enabled", 1, []),
        (2, "pan", 5, [5, 6]),
        (2, "accent", 1, [1]),
    ]
    assert a.report(out, 2, rows) == 1
    lines = out.read_text().splitlines()[1:]
    assert [line.split(",")[-1] for line in lines] == ["0", "0", "0", "1"]
    assert "3 values differ" in capsys.readouterr().err


def test_fields_are_loaded_from_rust_source(tmp_path):
    assert a.ALL_FIELDS == a.load_fields_from_rust(a.RUST_SRC)
    mutated = (
        a.RUST_SRC.read_text(encoding="utf-8")
        .replace("const ENABLED_BIT: usize = 138;", "const ENABLED_BIT: usize = 139;")
        .replace("const LENGTH_BIT: usize = 206;", "const LENGTH_BIT: usize = 207;")
        .replace(
            "let accent = r.read_bits(32)?;\n        let gate = r.read_bits(32)?;",
            "let gate = r.read_bits(32)?;\n        let accent = r.read_bits(32)?;",
        )
    )
    copy = tmp_path / "synth_pattern.rs"
    copy.write_text(mutated, encoding="utf-8")
    parsed = {f.name: (f.offset, f.width) for f in a.load_fields_from_rust(copy)}
    assert parsed == {
        "enabled": (139, 1),
        "steps": (207, 4),
        "gate": (211, 32),
        "accent": (243, 32),
        "pan": (275, 32),
    }
