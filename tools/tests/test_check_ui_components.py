"""Tests of `tools/check_ui_components.py`."""

import subprocess
from pathlib import Path

import check_ui_components as ui

SOURCE = """
// egui::Button::new in a comment does not count
fn page(ui: &mut Ui) {
    ui.add(egui::Button::new("x"));
    ui.button("y");
    let c = Color32::from_rgb(1, 2, 3);
    let t = Color32::TRANSPARENT;
    ui.add_space(6.0);
    ui.label(RichText::new("z").size(9.5).color(c));
    ui.add_space(tokens::GAP);
}

#[cfg(test)]
mod tests {
    fn t(ui: &mut Ui) {
        ui.button("only a test");
    }
}
"""


def tree(tmp_path: Path, text: str = SOURCE) -> Path:
    for rel in (
        "crates/nord-gui/src/modern_ui/page.rs",
        "crates/nord-gui/src/modern_ui/components/chip.rs",
        "crates/nord-gui/src/modern_ui/page_tests.rs",
    ):
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    (tmp_path / "crates/nord-plugin/src").mkdir(parents=True)
    (tmp_path / "tools").mkdir()
    return tmp_path


def test_counts_only_app_code_outside_the_components(tmp_path: Path) -> None:
    page = "crates/nord-gui/src/modern_ui/page.rs"
    assert ui.count(tree(tmp_path)) == {
        (page, "widget"): 2,
        (page, "colour"): 1,
        (page, "size"): 2,
    }


def test_more_fails_and_fewer_asks_for_a_lower_baseline(tmp_path: Path) -> None:
    root = tree(tmp_path)
    assert ui.main(["--write"], root) == 0
    assert ui.main([], root) == 0
    page = root / "crates/nord-gui/src/modern_ui/page.rs"
    page.write_text(SOURCE.replace('ui.button("y");', 'ui.button("y");\n ui.button("w");'))
    assert ui.main([], root) == 1
    page.write_text(SOURCE.replace('ui.button("y");', ""))
    assert ui.main([], root) == 1
    assert ui.main(["--write"], root) == 0


def test_a_baseline_line_may_not_grow() -> None:
    old = ui.parse("2 widget a.rs\n# comment\n")
    assert ui.grown(old, ui.parse("1 widget a.rs\n")) == []
    assert ui.grown(old, ui.parse("3 widget a.rs\n1 size a.rs\n")) == [
        "a.rs: size 0 -> 1",
        "a.rs: widget 2 -> 3",
    ]


def git(root: Path, *args: str) -> str:
    who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
    return subprocess.run(
        ["git", *who, *args], cwd=root, check=True, capture_output=True, encoding="utf-8"
    ).stdout.strip()


def test_splitting_a_file_passes_against_the_base_but_new_ui_does_not(tmp_path: Path) -> None:
    root = tree(tmp_path)
    assert ui.main(["--write"], root) == 0
    git(root, "init", "-q")
    git(root, "add", "-A")
    git(root, "commit", "-qm", "base")
    base = git(root, "rev-parse", "HEAD")
    page = root / "crates/nord-gui/src/modern_ui/page.rs"
    part = root / "crates/nord-gui/src/modern_ui/part.rs"

    # one button moves into a new file
    page.write_text(SOURCE.replace('ui.button("y");', ""))
    part.write_text('fn f(ui: &mut Ui) { ui.button("y"); }')
    assert ui.main(["--write", "--base", base], root) == 0

    # the new file may not bring more than the old one gave up
    part.write_text('fn f(ui: &mut Ui) { ui.button("y"); ui.button("w"); }')
    assert ui.main(["--write", "--base", base], root) == 1

    # a file that was there may not grow, even when another shrinks
    other = root / "crates/nord-gui/src/modern_ui/other.rs"
    other.write_text(SOURCE)
    git(root, "add", "-A")
    part.unlink()
    page.write_text(SOURCE)
    assert ui.main(["--write"], root) == 0
    git(root, "add", "-A")
    git(root, "commit", "-qm", "two files")
    base = git(root, "rev-parse", "HEAD")
    page.write_text(SOURCE.replace('ui.button("y");', 'ui.button("y");\n ui.button("w");'))
    other.write_text(SOURCE.replace('ui.button("y");', ""))
    assert ui.main(["--write", "--base", base], root) == 1


def test_a_raw_slider_fails_even_with_a_baseline_line(tmp_path: Path, capsys) -> None:
    root = tree(tmp_path, "fn f(ui: &mut Ui) { ui.add(egui::Slider::new(&mut v, 0.0..=1.0)); }")
    assert ui.main(["--write"], root) == 1
    assert "TrackSlider" in capsys.readouterr().out
    page = root / "crates/nord-gui/src/modern_ui/page.rs"
    page.write_text("fn f(ui: &mut Ui) { TrackSlider::allocate(ui); }", encoding="utf-8")
    assert ui.main(["--write"], root) == 0
