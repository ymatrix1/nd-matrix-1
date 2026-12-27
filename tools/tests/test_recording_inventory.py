"""Tests for tools/recording_inventory.py on small temporary files."""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import recording_inventory as ri  # noqa: E402


def test_clean_drops_the_session_id() -> None:
    url = "https://www.norduserforum.com/viewtopic.php?t=5&amp;sid=abc123."
    assert ri.clean(url) == "https://www.norduserforum.com/viewtopic.php?t=5"


def test_links_of_reads_urls_file_names_and_bare_ids() -> None:
    text = (
        "see <https://youtu.be/AAAAAAAAAAA> and `Some video [BBBBBBBBBBB].webm`, "
        "clip `z0UQuhlwkWI`, https://soundcloud.com/x/y. https://github.com/a/b"
    )
    watch = "https://www.youtube.com/watch?v="
    assert ri.links_of(text) == {
        ("youtube", watch + "AAAAAAAAAAA"),
        ("youtube", watch + "BBBBBBBBBBB"),
        ("youtube", watch + "z0UQuhlwkWI"),
        ("soundcloud", "https://soundcloud.com/x/y"),
    }


def test_cited_lists_the_notes_of_a_link(tmp_path: Path) -> None:
    link = "https://www.norduserforum.com/viewtopic.php?t=1"
    (tmp_path / "a.md").write_text(link)
    (tmp_path / "b.md").write_text(link + "&sid=zz")
    (tmp_path / "recording-inventory.md").write_text(link)
    assert ri.cited(tmp_path) == [["norduserforum", link, "a b"]]


def test_files_and_verify_round_trip(tmp_path: Path) -> None:
    (tmp_path / "A_demo.mp3").write_bytes(b"abc")
    listing = f"set\thttps://p\thttps://m/A%20demo.mp3\t{tmp_path / 'A_demo.mp3'}\n"
    rows = ri.file_rows(listing)
    assert rows[0][3:] == ["3", hashlib.sha256(b"abc").hexdigest()]
    table = ri.to_csv(("set", "page", "url", "bytes", "sha256"), rows)
    assert ri.verify(table, tmp_path) == []
    (tmp_path / "A_demo.mp3").write_bytes(b"abd")
    assert ri.verify(table, tmp_path) == ["A demo.mp3"]


def test_main_prints_csv(tmp_path: Path, capsys) -> None:
    (tmp_path / "a.md").write_text("https://youtu.be/AAAAAAAAAAA")
    assert ri.main(["links", str(tmp_path)]) == 0
    assert capsys.readouterr().out.splitlines()[0] == "kind,url,notes"
