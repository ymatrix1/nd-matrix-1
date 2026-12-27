from __future__ import annotations

import subprocess

import check_controls as cc


def test_entries_skip_comments_and_blanks():
    assert cc.entries("# c\n\na\n b \n") == {"a", "b"}


def test_growth_rejects_new_lines_but_allows_a_gap_to_get_its_id():
    assert cc.growth({"a", "b"}, {"a"}) == []
    assert cc.growth({"a"}, {"a", "b"}) == ["b"]
    assert cc.growth({"gap:x"}, {"synth.x"}) == []
    assert cc.growth({"gap:x"}, {"synth.x", "synth.y"}) == ["synth.x", "synth.y"]


def test_main_compares_with_the_base_commit(tmp_path):
    def git(*args):
        cmd = ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *args]
        out = subprocess.run(cmd, cwd=tmp_path, check=True, capture_output=True, text=True)
        return out.stdout.strip()

    base_file = tmp_path / cc.BASELINE_REL
    base_file.parent.mkdir()
    base_file.write_text("a\n", encoding="utf-8")
    git("init", "-q")
    git("add", ".")
    git("commit", "-qm", "base")
    sha = git("rev-parse", "HEAD")
    assert cc.main(["--base", sha], tmp_path) == 0
    base_file.write_text("a\nb\n", encoding="utf-8")
    assert cc.main(["--base", sha], tmp_path) == 1
    assert cc.main([], tmp_path) == 0
