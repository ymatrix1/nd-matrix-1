"""Unit tests for tools/check_verified.py on a synthetic tree."""

from __future__ import annotations

import subprocess
from pathlib import Path

import check_verified as cv

LIB = """\
/// VERIFIED: no check at all.
pub const BARE: u32 = 1;

/// VERIFIED: checked by `tests::table_matches_image`.
pub const BY_TEST: u32 = 2;

/// VERIFIED: the words, `python tools/real_tool.py check`.
pub const BY_TOOL: u32 = 3;

/// VERIFIED: checked by `tools/gone.py`.
pub const GONE_TOOL: u32 = 4;

/// VERIFIED: checked by `tests::renamed_away`.
pub const GONE_TEST: u32 = 5;

/// Not VERIFIED: a guess. ASSUMED.
pub const GUESS: u32 = 6;

const URL: &str = "http://VERIFIED";
pub const TRAILING: u32 = 7; // VERIFIED: by hand

#[cfg(test)]
mod tests {
    /// VERIFIED: this very test.
    #[test]
    fn table_matches_image() {
        // VERIFIED: inside a test body
        assert_eq!(1, 1);
    }
}
"""


def tree(tmp_path: Path, lib: str = LIB) -> Path:
    src = tmp_path / "crates" / "x" / "src"
    src.mkdir(parents=True)
    (src / "lib.rs").write_text(lib, encoding="utf-8")
    (tmp_path / "tools" / "tests").mkdir(parents=True)
    (tmp_path / "tools" / "real_tool.py").write_text("", encoding="utf-8")
    return tmp_path


def keys(root: Path) -> list[str]:
    return [k.removeprefix("crates/x/src/lib.rs :: ") for k, *_ in cv.scan(root)[0]]


def test_only_tags_without_an_existing_check_are_violations(tmp_path: Path) -> None:
    assert keys(tree(tmp_path)) == [
        "const BARE :: no check named",
        "const GONE_TOOL :: missing tools/gone.py",
        "const GONE_TEST :: missing tests::renamed_away",
        "const TRAILING :: no check named",
    ]


def test_bare_long_test_names_pytest_names_and_prefixes_count(tmp_path: Path) -> None:
    root = tree(
        tmp_path,
        "/// VERIFIED: `the_long_name`.\nconst A: u8 = 0;\n"
        "/// VERIFIED: `test_py_side`.\nconst B: u8 = 0;\n"
        "/// VERIFIED: `tests::the_long_*`.\nconst C: u8 = 0;\n"
        "/// VERIFIED: the word `short`.\nconst D: u8 = 0;\n"
        "#[test]\nfn the_long_name() {}\n#[test]\nfn short() {}\n",
    )
    (root / "tools" / "tests" / "test_a.py").write_text("def test_py_side():\n    pass\n")
    assert keys(root) == ["const D :: no check named"]


def test_a_module_doc_and_a_field_have_stable_anchors(tmp_path: Path) -> None:
    root = tree(tmp_path, "//! VERIFIED.\nstruct S {\n    /// VERIFIED.\n    pub gain: f32,\n}\n")
    assert keys(root) == ["//! :: no check named", "field gain :: no check named"]


def test_the_baseline_only_shrinks(tmp_path: Path, capsys) -> None:
    root = tree(tmp_path)
    assert cv.main(["--write-baseline"], root) == 0
    baseline = root / cv.BASELINE_REL
    assert cv.main([], root) == 0
    assert "exists, not that it runs" in capsys.readouterr().out

    lib = root / "crates" / "x" / "src" / "lib.rs"
    lib.write_text(LIB + "/// VERIFIED.\nconst NEW: u8 = 0;\n", encoding="utf-8")
    assert cv.main([], root) == 1
    assert "new violation" in capsys.readouterr().out

    lib.write_text(LIB.replace("VERIFIED: no check at all", "ASSUMED"), encoding="utf-8")
    assert cv.main([], root) == 1
    assert "stale baseline line" in capsys.readouterr().out
    assert cv.main(["--write-baseline"], root) == 0
    assert "const BARE" not in baseline.read_text(encoding="utf-8")


def test_a_line_added_to_the_baseline_fails_against_the_base_commit(tmp_path: Path) -> None:
    root = tree(tmp_path)

    def git(*args: str) -> str:
        cmd = ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]
        done = subprocess.run([*cmd, *args], cwd=root, check=True, capture_output=True, text=True)
        return done.stdout.strip()

    git("init", "-q")
    git("add", "-A")
    git("commit", "-qm", "no baseline yet")
    first = git("rev-parse", "HEAD")
    assert cv.main(["--write-baseline", "--base", first], root) == 0  # introducing it is allowed
    git("add", "-A")
    git("commit", "-qm", "baseline")
    second = git("rev-parse", "HEAD")
    lib = root / "crates" / "x" / "src" / "lib.rs"
    lib.write_text(LIB + "/// VERIFIED.\nconst NEW: u8 = 0;\n", encoding="utf-8")
    assert cv.main(["--write-baseline", "--base", second], root) == 1


def test_the_repository_passes() -> None:
    assert cv.main([]) == 0
