#!/usr/bin/env python3
"""Check the matrix of manual behaviours in `docs/manual-features.tsv`.

The matrix has one row per behaviour the Nord Stage 4 manual v1.6X describes, with its status in
this emulator. The check keeps each status tied to the tree: renaming or deleting a cited test or
file fails CI until the row is updated. It proves that the cited test exists, not that it passes
or that it tests the whole behaviour.

Usage: python tools/check_manual_features.py

Tab separated columns: id, page, section, behaviour, status, evidence, note.

* `tested`: evidence `path#test_name`, a `#[test]` function or a Python `test_*` function;
* `untested`, `partial`: evidence `path` or `path#symbol`;
* `missing`, `hardware` (physical, outside an emulator): no evidence;
* `partial` and `missing` need a note that says what is absent;
* every manual page has a row or is listed in the `# pages without behaviour:` comment.
"""

from __future__ import annotations

import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MATRIX = Path("docs/manual-features.tsv")
COLUMNS = ["id", "page", "section", "behaviour", "status", "evidence", "note"]
STATUSES = ("tested", "untested", "partial", "missing", "hardware")
PAGES = 76
SKIP_PREFIX = "# pages without behaviour:"


def is_test(text: str, path: str, name: str) -> bool:
    """`name` is a test function of the file."""
    if path.endswith(".py"):
        return (
            name.startswith("test_") and re.search(rf"\bdef {re.escape(name)}\b", text) is not None
        )
    lines = text.splitlines()
    head = re.compile(rf"\bfn {re.escape(name)}\b")
    for i, line in enumerate(lines):
        if not head.search(line):
            continue
        # walk back over the attributes and comments that belong to this function
        j = i
        while j >= 0 and (j == i or lines[j].lstrip().startswith(("#[", "//"))):
            if re.search(r"#\[(tokio::)?test\]", lines[j]):
                return True
            j -= 1
    return False


def check_evidence(root: Path, status: str, evidence: str) -> str | None:
    """Error text for the evidence of one row, or None."""
    if status in ("missing", "hardware"):
        return f"{status} takes no evidence" if evidence else None
    if not evidence:
        return f"{status} needs evidence"
    path, _, symbol = evidence.partition("#")
    file = root / path
    if not file.is_file():
        return f"no file {path}"
    if status == "tested" and not symbol:
        return "tested needs path#test_name"
    if not symbol:
        return None
    text = file.read_text(encoding="utf-8", errors="replace")
    if status == "tested":
        return None if is_test(text, path, symbol) else f"{symbol} is not a test in {path}"
    found = re.search(rf"(?<![A-Za-z0-9_]){re.escape(symbol)}(?![A-Za-z0-9_])", text)
    return None if found else f"{symbol} is not in {path}"


def check(root: Path, text: str) -> tuple[list[str], Counter[str]]:
    """The problems of a matrix and the number of rows per status."""
    problems: list[str] = []
    counts: Counter[str] = Counter()
    ids: set[str] = set()
    seen: set[tuple[str, str]] = set()
    pages: set[int] = set()
    header = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith(SKIP_PREFIX):
            pages.update(int(p) for p in re.findall(r"\d+", line[len(SKIP_PREFIX) :]))
            continue
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        if not header:
            header = True
            if cells != COLUMNS:
                return [f"line {number}: the header must be {COLUMNS}"], counts
            continue
        if len(cells) != len(COLUMNS):
            problems.append(f"line {number}: {len(cells)} columns, not {len(COLUMNS)}")
            continue
        row = dict(zip(COLUMNS, cells, strict=True))
        where = f"line {number} ({row['id']})"
        if not row["id"] or row["id"] in ids:
            problems.append(f"{where}: empty or repeated id")
        ids.add(row["id"])
        if row["page"].isdigit() and 1 <= int(row["page"]) <= PAGES:
            pages.add(int(row["page"]))
        else:
            problems.append(f"{where}: page must be 1..{PAGES}")
        key = (row["page"], row["behaviour"].strip().lower())
        if not key[1] or key in seen:
            problems.append(f"{where}: empty or repeated behaviour on this page")
        seen.add(key)
        status = row["status"]
        if status not in STATUSES:
            problems.append(f"{where}: status {status!r} is not one of {STATUSES}")
            continue
        counts[status] += 1
        if status in ("partial", "missing") and not row["note"].strip():
            problems.append(f"{where}: {status} needs a note")
        error = check_evidence(root, status, row["evidence"].strip())
        if error:
            problems.append(f"{where}: {error}")
    if not header:
        problems.append("the matrix is empty")
    absent = sorted(set(range(1, PAGES + 1)) - pages)
    if absent:
        problems.append(f"manual pages with no row and not listed as without behaviour: {absent}")
    return problems, counts


def main(root: Path = ROOT) -> int:
    path = root / MATRIX
    if not path.is_file():
        print(f"check_manual_features: no {MATRIX}", file=sys.stderr)
        return 1
    problems, counts = check(root, path.read_text(encoding="utf-8"))
    for problem in problems:
        print(f"check_manual_features: {problem}", file=sys.stderr)
    if problems:
        return 1
    summary = ", ".join(f"{s} {counts[s]}" for s in STATUSES)
    print(f"check_manual_features: ok ({sum(counts.values())} behaviours: {summary})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
