import arm_program_synth_fields as a
import ns4_synth_fields as sf


def test_every_field_has_an_edit_value():
    table = a.edit_table()
    assert {f.name for f in a.ALL_FIELDS} == set(table)
    assert table["vibrato_rate"][0] == 0x105
    assert len({edit for edit, _, _ in table.values()}) == len(table)


def test_plan_stays_inside_the_range_and_the_width():
    table = a.edit_table()
    for variant in range(3):
        for (_, name), value in a.plan(table, variant).items():
            field = a.BY_FIELD[name]
            _, low, high = table[name]
            assert low <= a.expected(name, value) <= high, name
            if not field.signed:
                assert 0 <= value < 1 << field.width


def test_patch_writes_what_the_reader_reads():
    table = a.edit_table()
    values = a.plan(table, 1)
    blank = bytes(sf.NS4P_SYNTH_OFFSET + sf.SYNTH_PAYLOAD_LEN)
    payload = sf.synth_payload_from_ns4p(a.patch(blank, values))
    for layer in range(3):
        read = sf.read_layer_fields(payload, layer)
        for field in sf.FIELDS:
            if field.name not in a.SKIPPED:
                assert read[field.name] == values[layer, field.name], field.name
        assert read["legato"] * 2 + read["mono"] == values[layer, "voice_mode"]
        assert read["is_osc_mode"] == values[layer, "source"]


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
    rows = [(0, "glide", 12, [12, 12]), (1, "vibrato_delay", 6, [7])]
    assert a.report(out, 0, rows) == 0
    assert [line.split(",")[-1] for line in out.read_text().splitlines()[1:]] == ["1", "1"]


def test_report_fails_on_a_difference_and_still_writes_every_row(tmp_path, capsys):
    out = tmp_path / "bad.csv"
    rows = [
        (0, "glide", 12, [13]),
        (1, "glide", 5, []),
        (2, "glide", 5, [5, 6]),
        (2, "unison", 1, [1]),
    ]
    assert a.report(out, 2, rows) == 1
    lines = out.read_text().splitlines()[1:]
    assert [line.split(",")[-1] for line in lines] == ["0", "0", "0", "1"]
    assert "3 values differ" in capsys.readouterr().err
