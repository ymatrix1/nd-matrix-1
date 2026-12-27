import arm_arp_late_key as late


def test_a_setup_replaces_the_base_fields_it_names():
    assert late.patches("up") == late.BASE
    down = late.patches("down")
    assert "A.direction=1" in down and "A.direction=0" not in down
    assert "A.pattern_on=1" in late.patches("pattern")


def test_the_summary_splits_the_delays_by_outcome():
    rows = [
        {"setup": "up", "delay_ms": 9.5, "late": True},
        {"setup": "up", "delay_ms": 10.5, "late": False},
    ]
    assert late.summarize(rows) == "up: plays at once [9.5], waits [10.5]"


def _row(setup, delay, played, **extra):
    base = {"setup": setup, "delay_ms": delay, "late": played, "notes": int(played)}
    return base | {"accent": 0, "pan": 0, "windows": [240], "edge_ticks": None} | extra


def test_the_record_lists_every_setup_and_the_window():
    record = late.parse_record(late.RECORD.read_text(encoding="utf-8"))
    assert record["window_ticks"] == 10 * late.TICKS_PER_MS
    assert set(late.SETUPS) - {late.COLOUR} <= set(record)
    assert [name for name in late.SETUPS if record.get(name) == 0] == ["gate"]


def test_runs_become_record_items():
    rows = [
        _row("up", 9.0, True),
        _row("up", 11.0, False),
        _row("gate", 9.0, False),
        _row("gate", 11.0, False),
        _row("down", 9.0, True),
        _row("down", 11.0, True),
        _row("poly", 9.0, True),
        _row("poly", 11.0, False),
        _row(late.COLOUR, 9.0, True, accent=56),
        _row("kb-sync", 9.0, True, cut=True),
        _row("kb-sync", 11.0, False),
    ]
    got = late.measured(rows)
    assert got == {
        "up": 1,
        "gate": 0,
        "down": -1,
        "poly": 1,
        "late_notes_of_a_chord": 1,
        "late_step_accent": 56,
        "late_step_pan": 0,
        "kb-sync": 1,
        "kb_sync_cuts_late_note": 1,
        "window_ticks": 240,
    }


def test_a_difference_or_a_loose_edge_is_reported():
    strict = [_row("up", 9.0, True, edge_ticks=1), _row("up", 9.0, False, edge_ticks=0)]
    assert late.differences({"up": 1}, {"up": 1}, strict) == []
    loose = [strict[0], _row("up", 9.0, True, edge_ticks=0)]
    bad = late.differences({"up": 1, "gate": 0}, {"up": 0, "gate": 0}, loose)
    assert len(bad) == 2 and bad[0].startswith("up:") and bad[1].startswith("edge:")
