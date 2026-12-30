"""Fidelity counter of the README: how much of the emulator is VERIFIED, EMPIRICAL or ASSUMED.

Two measures, both kept in docs/research/data/fidelity-history.json:

* ``tags``: provenance tags (.agents/rules/provenance-in-code.md) in the comments of
  ``crates/nord-core/src``. ``snapshot`` counts the working tree and records the point.
* ``programs``: path uses of the 384 factory programs, copied by hand from
  docs/research/program-coverage.md (it needs the factory backup, which is not in git).

``render`` rewrites the block of README.md between the markers from that file.

Usage:
    python tools/fidelity_status.py snapshot --date 2026-12-24
    python tools/fidelity_status.py render
"""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DATA = "docs/research/data/fidelity-history.json"
SOURCES = "crates/nord-core/src"
START = "<!-- fidelity:start -->"
END = "<!-- fidelity:end -->"
TAGS = ("VERIFIED", "EMPIRICAL", "ASSUMED")
STATUSES = ("verified", "assumed", "unmodelled")
TAG_RE = re.compile(r"\b(" + "|".join(TAGS) + r")\b")


def count_tags(source_dir: Path) -> dict[str, int]:
    """Occurrences of each tag on the comment lines of the Rust files under ``source_dir``."""
    counts = dict.fromkeys(TAGS, 0)
    for path in sorted(source_dir.rglob("*.rs")):
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.lstrip().startswith("//"):
                for tag in TAG_RE.findall(line):
                    counts[tag] += 1
    return counts


def add_point(history: dict, date: str, counts: dict[str, int]) -> dict:
    """``history`` with the tag point of ``date`` added or replaced, ordered by date."""
    points = [p for p in history["tags"] if p["date"] != date]
    points.append({"date": date, **counts})
    return {**history, "tags": sorted(points, key=lambda p: p["date"])}


def percent(part: int, total: int) -> int:
    return round(100 * part / total) if total else 0


def shares(point: dict, keys: tuple[str, ...]) -> list[str]:
    total = sum(point[k] for k in keys)
    return [f"{point[k]:,} ({percent(point[k], total)} %)" for k in keys]


def chart(title: str, kind: str, dates: list[str], values: list[int]) -> list[str]:
    """A Mermaid chart, which GitHub draws from the Markdown itself."""
    axis = ", ".join(f'"{d[5:]}"' for d in dates)
    return [
        "```mermaid",
        "xychart-beta",
        f'    title "{title}"',
        f"    x-axis [{axis}]",
        '    y-axis "%" 0 --> 100',
        f"    {kind} [{', '.join(map(str, values))}]",
        "```",
    ]


def render(history: dict) -> str:
    """The README block for ``history``, markers included."""
    programs, tags = history["programs"], history["tags"]
    lines = [
        START,
        "## How faithful is it today?",
        "",
        "**Not everything is exact yet.** We track where values and sound paths come from:",
        "",
        "| Label | Meaning |",
        "|---|---|",
        "| Verified | Checked against the Nord firmware or a file, by a repeatable check. "
        "Some checks need the Nord OS update file or factory bank, which are not in this "
        "repository |",
        "| Empirical | Fitted to a recording or by ear |",
        "| Assumed | A reasonable guess that is not confirmed |",
        "| Unmodelled | Not emulated: ignored or replaced by a placeholder |",
        "",
        "**Verified is about the firmware, not a physical Nord Stage 4.**",
        "Comparisons with recordings of real hardware are still few.",
        "",
        "### What the 384 factory programs use",
        "",
        "Each sound path a program uses counts once per use "
        "([method](docs/research/program-coverage.md)).",
        "In this table, Verified means that a firmware-verified algorithm runs on that path,",
        "not that every value in it was checked.",
        "",
        "| Date | Verified | Assumed | Unmodelled |",
        "|---|---|---|---|",
    ]
    lines += [f"| {p['date']} | {' | '.join(shares(p, STATUSES))} |" for p in programs]
    lines += ["", f"{history['programs_note']}", ""]
    lines += chart(
        "Verified share of program paths",
        "bar",
        [p["date"] for p in programs],
        [percent(p["verified"], sum(p[s] for s in STATUSES)) for p in programs],
    )
    lines += [
        "",
        "### Labels in the engine code over time",
        "",
        f"Labels in the comments of `{SOURCES}`.",
        "The count includes labels on file parsers, in test comments and on options that are",
        "off by default.",
        "This counts labels, not how much each one is heard,",
        "so it moves less than the table above: new code brings new labels of every kind.",
        "",
        "| Date | Verified | Empirical | Assumed |",
        "|---|---|---|---|",
    ]
    lines += [f"| {p['date']} | {' | '.join(shares(p, TAGS))} |" for p in tags]
    lines += [""]
    if history.get("tags_note"):
        lines += [history["tags_note"], ""]
    lines += chart(
        "Verified share of the labels",
        "line",
        [p["date"] for p in tags],
        [percent(p["VERIFIED"], sum(p[t] for t in TAGS)) for p in tags],
    )
    lines += [
        "",
        "Update with `python tools/fidelity_status.py snapshot --date YYYY-MM-DD`, "
        "then `python tools/fidelity_status.py render`.",
        END,
    ]
    return "\n".join(lines)


def replace_block(readme: str, block: str) -> str:
    """``readme`` with the text between the markers (included) replaced by ``block``."""
    if readme.count(START) != 1 or readme.count(END) != 1:
        raise ValueError(f"README needs exactly one {START} and one {END}")
    head, rest = readme.split(START)
    _, tail = rest.split(END)
    return head + block + tail


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    sub = ap.add_subparsers(dest="command", required=True)
    snap = sub.add_parser("snapshot", help="count the tags of the working tree")
    snap.add_argument("--date", required=True, help="date of the point, YYYY-MM-DD")
    sub.add_parser("render", help="rewrite the README block")
    args = ap.parse_args(argv)

    data = root / DATA
    history = json.loads(data.read_text(encoding="utf-8"))
    if args.command == "snapshot":
        history = add_point(history, args.date, count_tags(root / SOURCES))
        data.write_text(json.dumps(history, indent=2) + "\n", encoding="utf-8", newline="\n")
        print(history["tags"][-1])
    else:
        readme = root / "README.md"
        text = replace_block(readme.read_text(encoding="utf-8"), render(history))
        readme.write_text(text, encoding="utf-8", newline="\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
