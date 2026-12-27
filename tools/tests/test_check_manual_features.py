"""Tests of `tools/check_manual_features.py`."""

from __future__ import annotations

from pathlib import Path

import check_manual_features as cmf

HEADER = "\t".join(cmf.COLUMNS)
ALL_OTHER_PAGES = cmf.SKIP_PREFIX + " " + " ".join(str(p) for p in range(2, cmf.PAGES + 1))


def row(**over: str) -> str:
    cells = {
        "id": "M1",
        "page": "1",
        "section": "Organ",
        "behaviour": "Drawbars set nine levels",
        "status": "tested",
        "evidence": "a.rs#a_test",
        "note": "",
    } | over
    return "\t".join(cells[c] for c in cmf.COLUMNS)


def tree(tmp_path: Path) -> Path:
    (tmp_path / "a.rs").write_text("#[test]\nfn a_test() {}\n\nfn helper() {}\n")
    (tmp_path / "t.py").write_text("def test_one():\n    pass\n")
    return tmp_path


def problems(root: Path, *rows: str) -> list[str]:
    return cmf.check(root, "\n".join([ALL_OTHER_PAGES, HEADER, *rows]))[0]


def test_a_row_with_a_real_test_passes_and_is_counted(tmp_path: Path) -> None:
    root = tree(tmp_path)
    found, counts = cmf.check(root, "\n".join([ALL_OTHER_PAGES, HEADER, row()]))
    assert found == []
    assert counts["tested"] == 1
    assert problems(root, row(evidence="t.py#test_one")) == []


def test_evidence_must_exist_and_a_helper_is_not_a_test(tmp_path: Path) -> None:
    root = tree(tmp_path)
    assert problems(root, row(evidence="a.rs#helper"))
    assert problems(root, row(evidence="a.rs#gone"))
    assert problems(root, row(evidence="b.rs#a_test"))
    assert problems(root, row(status="untested", evidence="a.rs#help"))
    assert not problems(root, row(status="untested", evidence="a.rs#helper"))


def test_status_rules(tmp_path: Path) -> None:
    root = tree(tmp_path)
    assert problems(root, row(status="done"))
    assert problems(root, row(status="missing", evidence=""))  # no note
    assert problems(root, row(status="missing", note="absent"))  # evidence
    assert not problems(root, row(status="missing", evidence="", note="absent"))
    assert not problems(root, row(status="hardware", evidence=""))
    assert problems(root, row(status="partial", evidence="a.rs"))


def test_ids_behaviours_pages_and_header(tmp_path: Path) -> None:
    root = tree(tmp_path)
    assert problems(root, row(), row(behaviour="another"))  # repeated id
    assert problems(root, row(), row(id="M2"))  # repeated behaviour
    assert problems(root, row(page="99"))
    assert cmf.check(root, "\n".join([HEADER, row()]))[0]  # pages 2.. are not covered
    assert cmf.check(root, "a\tb")[0]
    assert cmf.check(root, "")[0]


def test_the_repository_matrix_is_well_formed() -> None:
    assert cmf.main() == 0
