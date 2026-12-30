#!/usr/bin/env python3
"""Ratchet: UI drawn outside the shared components may only shrink.

Every screen of the Modern UI and of the plugin editor is meant to be built from
`modern_ui/components`, which reads colours and sizes from `modern_ui/theme`. This check counts,
per file, what still bypasses them:

- `widget`: a raw `egui` control, window or frame;
- `colour`: a literal colour;
- `size`: a literal font size, radius, stroke, gap, margin or size.

`tools/ui-components-baseline.txt` lists every remaining count. A file over its count fails, and so
does a file under it until the baseline is lowered (`--write`). With `--base <sha>` the baseline may
not grow since that commit: no file that was there may gain, and no category total may rise. A new
file may take counts, so a long file can be split or renamed. The work ends when the baseline is
empty.

Usage: python tools/check_ui_components.py [--base <sha>] [--write]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE_REL = "tools/ui-components-baseline.txt"
SOURCES = ("crates/nord-gui/src", "crates/nord-plugin/src")
# The places allowed to use `egui` directly, each with its reason. An exception is added here,
# with a reason, never to the baseline.
EXEMPT = {
    "crates/nord-gui/src/modern_ui/components/": "the components themselves",
    "crates/nord-gui/src/modern_ui/theme/": "where the colour and size tokens are defined",
    "crates/nord-gui/src/modern_ui/theme.rs": "where the colour and size tokens are defined",
}

NUMBER = r"-?\d+(?:\.\d+)?(?:_f32)?"
PATTERNS = {
    "widget": (
        r"egui::(?:Button|Slider|DragValue|TextEdit|ComboBox|Checkbox|RadioButton)::",
        r"egui::(?:Window|Modal|Frame|Area)::",
        r"\.(?:button|small_button|checkbox|radio|radio_value|toggle_value|selectable_label"
        r"|selectable_value|menu_button|slider|text_edit_singleline|text_edit_multiline"
        r"|color_edit_button_srgba|color_edit_button_srgb|hyperlink_to|link)\(",
    ),
    "colour": (
        r"Color32::from_\w+\(",
        r"Color32::(?!TRANSPARENT\b)[A-Z][A-Z_]+\b",
    ),
    "size": (
        rf"\.size\(\s*{NUMBER}\s*\)",
        rf"\.add_space\(\s*{NUMBER}\s*\)",
        rf"CornerRadius::same\(\s*{NUMBER}",
        rf"Stroke::new\(\s*{NUMBER}",
        rf"Margin::(?:same|symmetric)\(\s*{NUMBER}",
        rf"(?:Vec2::new|egui::vec2)\(\s*{NUMBER}\s*,",
        rf"add_sized\(\s*\[\s*{NUMBER}",
        rf"FontId::(?:new|proportional|monospace)\(\s*{NUMBER}",
    ),
}


# Sliders have one component, so a raw one fails outright: no baseline line allows it.
RAW_SLIDER = r"egui::Slider::|\.slider\("


def raw_sliders(root: Path) -> list[str]:
    found = []
    for source in SOURCES:
        for path in sorted((root / source).rglob("*.rs")):
            rel = path.relative_to(root).as_posix()
            if is_test_file(rel) or any(rel.startswith(e) for e in EXEMPT):
                continue
            if re.search(RAW_SLIDER, code_of(path.read_text(encoding="utf-8"))):
                found.append(rel)
    return found


def code_of(text: str) -> str:
    """`text` without comments and without its `#[cfg(test)] mod`."""
    text = text.replace("\r\n", "\n")
    text = re.split(r"#\[cfg\(test\)\]\n(?:#\[[^\n]*\]\n)*(?:pub(?:\([^)]*\))? )?mod \w+ \{", text)[
        0
    ]
    return re.sub(r"//[^\n]*", "", text)


def is_test_file(rel: str) -> bool:
    parts = rel.split("/")
    name = parts[-1]
    return (
        name.endswith("_tests.rs")
        or name in ("tests.rs", "support.rs")
        or any(p == "tests" or p.endswith("_tests") for p in parts[:-1])
    )


def count(root: Path) -> dict[tuple[str, str], int]:
    """(path, category) to the number of places, zero counts left out."""
    found: dict[tuple[str, str], int] = {}
    for source in SOURCES:
        for path in sorted((root / source).rglob("*.rs")):
            rel = path.relative_to(root).as_posix()
            if is_test_file(rel) or any(rel.startswith(e) for e in EXEMPT):
                continue
            code = code_of(path.read_text(encoding="utf-8"))
            for category, patterns in PATTERNS.items():
                n = sum(len(re.findall(p, code)) for p in patterns)
                if n:
                    found[(rel, category)] = n
    return found


def parse(text: str) -> dict[tuple[str, str], int]:
    out = {}
    for line in text.splitlines():
        if line.strip() and not line.startswith("#"):
            n, category, rel = line.split()
            out[(rel, category)] = int(n)
    return out


def render(found: dict[tuple[str, str], int]) -> str:
    head = "# count category path: see tools/check_ui_components.py. May only shrink.\n"
    return head + "".join(f"{n} {c} {p}\n" for (p, c), n in sorted(found.items()))


def grown(old: dict[tuple[str, str], int], new: dict[tuple[str, str], int]) -> list[str]:
    return [
        f"{p}: {c} {old.get((p, c), 0)} -> {n}"
        for (p, c), n in sorted(new.items())
        if n > old.get((p, c), 0)
    ]


def raised_since(
    old: dict[tuple[str, str], int], new: dict[tuple[str, str], int], new_files: set[str]
) -> list[str]:
    """What grew: lines of files that were there before, and category totals."""
    kept = {k: n for k, n in new.items() if k[0] not in new_files}

    def totals(found: dict[tuple[str, str], int]) -> dict[tuple[str, str], int]:
        out: dict[tuple[str, str], int] = {}
        for (_, category), n in found.items():
            out[("all files", category)] = out.get(("all files", category), 0) + n
        return out

    return grown(old, kept) + grown(totals(old), totals(new))


def show(root: Path, sha: str, rel: str) -> str | None:
    """`rel` at `sha`, or None when that commit has no such file."""
    subprocess.run(["git", "cat-file", "-e", f"{sha}^{{commit}}"], cwd=root, check=True)
    shown = subprocess.run(
        ["git", "show", f"{sha}:{rel}"], cwd=root, capture_output=True, encoding="utf-8"
    )
    return shown.stdout if shown.returncode == 0 else None


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--base", help="fail if the baseline grew since this commit")
    ap.add_argument("--write", action="store_true", help="rewrite the baseline from the sources")
    args = ap.parse_args(argv)
    baseline = root / BASELINE_REL
    found = count(root)
    if args.write:
        baseline.write_text(render(found), encoding="utf-8")
    listed = parse(baseline.read_text(encoding="utf-8"))
    over = grown(listed, found)
    under = grown(found, listed)
    old = show(root, args.base, BASELINE_REL) if args.base else None
    raised = []
    if old is not None:
        new_files = {p for p, _ in listed if show(root, args.base, p) is None}
        raised = raised_since(parse(old), listed, new_files)
    for title, lines in (
        ("Raw egui sliders (use modern_ui/components TrackSlider)", raw_sliders(root)),
        ("New UI outside the components (use modern_ui/components and the tokens)", over),
        ("The baseline is too high (run with --write)", under),
        (f"{BASELINE_REL} grew (it may only shrink)", raised),
    ):
        if lines:
            print(f"{title}:")
            for line in lines:
                print(f"  - {line}")
    totals = {c: sum(n for (_, k), n in found.items() if k == c) for c in PATTERNS}
    files = len({p for p, _ in found})
    summary = ", ".join(f"{n} {c}" for c, n in totals.items())
    print(f"UI component ratchet: {files} files remain ({summary}).")
    return 1 if over or under or raised or raw_sliders(root) else 0


if __name__ == "__main__":
    sys.exit(main())
