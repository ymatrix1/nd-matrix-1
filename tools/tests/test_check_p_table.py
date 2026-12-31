from __future__ import annotations

import check_p_table as cpt


def test_parse_p_table_rows_extracts_core_constants() -> None:
    src = cpt.P_TABLE_RS.read_text(encoding="utf-8")
    rows = cpt.parse_p_table_rows(src)
    assert rows["SAW"].gain == 0.4
    assert rows["PULSE"].gain == 0.27
    assert rows["NOISE"].gain == 0.4
    assert rows["SHAPE"].shape == 1.0
    assert rows["MULTI"].gain == 3.8
    assert rows["SUPER"].gain == 2.4
    assert rows["SUPER1"].gain == 1.6
    assert rows["SHAPE_SINE"].gain == 0.5
    assert rows["PBlock::IDLE"].gain == 1.0


def test_parse_enum_stage_docs_matches_known_variants() -> None:
    src = cpt.P_TABLE_RS.read_text(encoding="utf-8")
    docs = cpt.parse_enum_stage_docs(src)
    assert docs["PureSaw"] == "0x1215fb"
    assert docs["PurePulse"] == "0x121b99"
    assert docs["ShapeTriangle"] == "0x1212d3"
    assert docs["ShapeSaw"] == "0x12169d"
    assert docs["ShapeSquare"] == "0x121ab5"
    assert docs["Multi"] == "0x121c54"
    assert docs["Super"] == "0x121d6d"
    assert docs["Noise"] == "0x121fd8"


def test_check_all_passes_on_repo_data() -> None:
    errors, notes = cpt.check_all()
    assert errors == []
    assert any("MULTI fallback" in n for n in notes)
    assert any("pulse 33%" in n for n in notes)
    assert any("pulse 10%" in n for n in notes)
    assert any("oracle divergence shapesq" in n for n in notes)
    assert any("oracle divergence super" in n for n in notes)


def test_changed_match_arm_is_reported(tmp_path) -> None:
    src = cpt.P_TABLE_RS.read_text(encoding="utf-8")
    arm = "(0, 2) => Self::PureSaw"
    assert arm in src
    mutated = tmp_path / "p_table.rs"
    mutated.write_text(src.replace(arm, "(0, 2) => Self::Noise"), encoding="utf-8")
    errors, _ = cpt.check_all(p_table_path=mutated)
    assert "from_category_wave(0, 2) is Noise, expected PureSaw" in errors
