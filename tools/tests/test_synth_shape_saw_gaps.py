import synth_shape_saw_gaps as sg


def test_row_takes_the_anchor_off_the_level_only():
    got = sg.row("p", "default", "wet", {"level": 9.1, "colour": 3.0, "width": -0.8}, 10.0)
    assert got["level_db"] == "-0.9"
    assert got["colour_db"] == "3.0"
    assert got["width_db"] == "-0.8"


def test_the_switch_sets_cover_both_switches_alone_and_together():
    assert sg.SETS["default"] == []
    both = sg.SETS["fw-shape"] + sg.SETS["linear-attack"]
    assert sg.SETS["fw-shape+linear-attack"] == both
