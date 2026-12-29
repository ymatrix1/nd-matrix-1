#!/usr/bin/env python3
"""Status of every Nord OS update against the runtime loaders, one row per check and one column
per version (bean ``ns4-c6kq``).

    cargo build --release -p nord-tools --bin os-update-status
    python tools/ns4_update_matrix.py                      # every update in .reference/
    python tools/ns4_update_matrix.py a.zip b.exe --csv out.csv

Each file is read by one ``os-update-status`` process (the loaders cache per process). The output
holds derived values only: versions, sizes, hashes, counts and ``ok`` / ``fail``. The exit code
is 1 when the newest version fails a check or any file cannot be read, so a release script can
gate on it.
"""

from __future__ import annotations

import argparse
import csv
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BINARY = (
    ROOT / "target" / "release" / ("os-update-status" + (".exe" if sys.platform == "win32" else ""))
)
UPDATE_SUFFIXES = (".zip", ".exe", ".dmg")
# `Update Nord Stage 4 OS v1.68.zip` (the vendor name) or `os1.68.zip` (AGENTS.md).
UPDATE_NAME = re.compile(r"(OS v|^os)\d")
# Rows that identify the file; every other row is a check.
IDENTITY = ("version", "container_len", "container_fnv", "code_len", "code_fnv")


def parse_report(text: str) -> dict[str, str]:
    """``key value`` lines of ``os-update-status``."""
    rows = {}
    for line in text.splitlines():
        key, sep, value = line.partition(" ")
        if sep:
            rows[key] = value
    return rows


def run_status(path: Path, binary: Path = BINARY) -> dict[str, str]:
    """The rows of one update file; a file the binary refuses gives one ``error`` row."""
    done = subprocess.run([str(binary), str(path)], capture_output=True, text=True, check=False)
    if done.returncode != 0:
        return {"error": done.stderr.strip() or f"exit {done.returncode}"}
    return parse_report(done.stdout)


def version_label(rows: dict[str, str], path: Path) -> str:
    """``v1.68`` from the container version (168), else the file name."""
    number = rows.get("version", "")
    if re.fullmatch(r"1\d\d", number):
        return f"v1.{number[1:]}"
    return path.stem


def find_updates(folder: Path) -> list[Path]:
    """Update files in ``folder`` (not recursive)."""
    if not folder.is_dir():
        return []
    found = (
        p
        for p in folder.iterdir()
        if p.suffix.lower() in UPDATE_SUFFIXES and UPDATE_NAME.search(p.name)
    )
    # by name: `Path` order ignores case on Windows
    return sorted(found, key=lambda p: p.name)


def collect(
    paths: list[Path], status: Callable[[Path], dict[str, str]] = run_status
) -> list[tuple[str, dict[str, str]]]:
    """``(label, rows)`` per file, oldest version first."""
    found = [(status(p), p) for p in paths]
    found.sort(key=lambda item: (item[0].get("version", ""), item[1].name))
    return [(version_label(rows, path), rows) for rows, path in found]


def cell(value: str) -> str:
    """Short table text: the reason of a failure is left to the notes under the table."""
    if value.startswith("fail"):
        return "**fail**"
    return value.split(" fnv1a64 ")[-1] if " fnv1a64 " in value else value


def check_names(results: list[tuple[str, dict[str, str]]]) -> list[str]:
    """Every row name, in the order first seen."""
    names: dict[str, None] = {}
    for _, rows in results:
        names.update(dict.fromkeys(rows))
    return list(names)


def markdown(results: list[tuple[str, dict[str, str]]]) -> str:
    """The matrix as a Markdown table."""
    labels = [label for label, _ in results]
    lines = [
        "| Check | " + " | ".join(labels) + " |",
        "|---|" + "---|" * len(labels),
    ]
    for name in check_names(results):
        cells = [cell(rows.get(name, "-")) for _, rows in results]
        lines.append(f"| `{name}` | " + " | ".join(cells) + " |")
    return "\n".join(lines) + "\n"


def failures(rows: dict[str, str]) -> list[str]:
    """Names of the checks that did not pass."""
    return [
        k for k, v in rows.items() if k == "error" or (k not in IDENTITY and v.startswith("fail"))
    ]


def write_csv(results: list[tuple[str, dict[str, str]]], path: Path) -> None:
    """Full values, failure reasons included (paths replaced by the file label)."""
    with path.open("w", newline="", encoding="utf-8") as f:
        out = csv.writer(f, lineterminator="\n")
        out.writerow(["check", *[label for label, _ in results]])
        for name in check_names(results):
            out.writerow([name, *[scrub(rows.get(name, "")) for _, rows in results]])


def scrub(value: str) -> str:
    """Drop the local path the loaders put in front of an error."""
    return re.sub(r"^fail: .*?(?:OS v|os)[\d.]+\.(?:zip|exe|dmg): ", "fail: ", value)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("files", nargs="*", type=Path, help="update files (default: .reference/)")
    ap.add_argument("--csv", type=Path, help="also write every value to this file")
    ap.add_argument("--binary", type=Path, default=BINARY, help="os-update-status to run")
    args = ap.parse_args(argv)
    paths = args.files or find_updates(ROOT / ".reference")
    if not paths:
        print("no update files (python tools/nord_os_urls.py lists the downloads)", file=sys.stderr)
        return 2
    if not args.binary.is_file():
        print(f"{args.binary} is missing: build os-update-status first", file=sys.stderr)
        return 2
    results = collect(paths, lambda p: run_status(p, args.binary))
    print(markdown(results), end="")
    if args.csv:
        write_csv(results, args.csv)
    return gate(results)


def gate(results: list[tuple[str, dict[str, str]]]) -> int:
    """1 when a file could not be read (it has no version, so it may be the newest) or the
    newest version fails a check."""
    unread = [label for label, rows in results if "error" in rows]
    if unread:
        print(f"could not read: {', '.join(unread)}", file=sys.stderr)
        return 1
    label, newest = results[-1]
    bad = failures(newest)
    if bad:
        print(f"{label} (newest) fails: {', '.join(bad)}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
