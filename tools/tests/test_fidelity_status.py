from __future__ import annotations

import json

import fidelity_status as fs
import pytest

HISTORY = {
    "programs_note": "Note under the table.",
    "programs": [{"date": "2026-11-15", "verified": 1, "assumed": 2, "unmodelled": 1}],
    "tags": [{"date": "2026-11-15", "VERIFIED": 3, "EMPIRICAL": 1, "ASSUMED": 0}],
}


def tree(tmp_path, history=HISTORY):
    src = tmp_path / fs.SOURCES / "synth"
    src.mkdir(parents=True)
    (src / "a.rs").write_text(
        "/// VERIFIED: x, ASSUMED: y\n  // EMPIRICAL\nconst VERIFIED: u8 = 1; // ASSUMED\n",
        encoding="utf-8",
    )
    data = tmp_path / fs.DATA
    data.parent.mkdir(parents=True)
    data.write_text(json.dumps(history), encoding="utf-8")
    (tmp_path / "README.md").write_text(
        f"a\n{fs.START}\nSTALE-TEXT\n{fs.END}\nb\n", encoding="utf-8"
    )
    return tmp_path


def test_only_comment_lines_are_counted(tmp_path):
    counts = fs.count_tags(tree(tmp_path) / fs.SOURCES)
    assert counts == {"VERIFIED": 1, "EMPIRICAL": 1, "ASSUMED": 1}


def test_snapshot_records_and_replaces_a_point(tmp_path):
    root = tree(tmp_path)
    for _ in range(2):
        assert fs.main(["snapshot", "--date", "2026-12-01"], root=root) == 0
    tags = json.loads((root / fs.DATA).read_text(encoding="utf-8"))["tags"]
    assert [p["date"] for p in tags] == ["2026-11-15", "2026-12-01"]
    assert tags[1]["VERIFIED"] == 1


def test_render_rewrites_only_the_block(tmp_path):
    root = tree(tmp_path)
    assert fs.main(["render"], root=root) == 0
    text = (root / "README.md").read_text(encoding="utf-8")
    assert text.startswith(f"a\n{fs.START}\n") and text.endswith(f"{fs.END}\nb\n")
    assert "STALE-TEXT" not in text
    assert "| 2026-11-15 | 1 (25 %) | 2 (50 %) | 1 (25 %) |" in text
    assert "| 2026-11-15 | 3 (75 %) | 1 (25 %) | 0 (0 %) |" in text
    assert "bar [25]" in text and "line [75]" in text


def test_missing_markers_are_an_error():
    with pytest.raises(ValueError, match="markers|exactly one"):
        fs.replace_block("no markers", "x")


def test_the_readme_matches_the_history_file():
    history = json.loads((fs.ROOT / fs.DATA).read_text(encoding="utf-8"))
    readme = (fs.ROOT / "README.md").read_text(encoding="utf-8")
    assert fs.replace_block(readme, fs.render(history)) == readme


def test_render_prints_the_tags_note_only_when_present():
    point = {"date": "2026-01-01", "verified": 1, "assumed": 1, "unmodelled": 0}
    tags = {"date": "2026-01-01", "VERIFIED": 1, "EMPIRICAL": 1, "ASSUMED": 1}
    history = {"programs": [point], "programs_note": "p", "tags": [tags]}
    assert "why it fell" not in fs.render(history)
    assert "why it fell" in fs.render({**history, "tags_note": "why it fell"})
