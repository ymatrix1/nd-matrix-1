#!/usr/bin/env python3
"""Every VERIFIED tag in crates/ names a check that exists (provenance-in-code.md).

A tag is a comment block (consecutive `//`, `///` or `//!` lines, or a trailing comment)
that says VERIFIED, not counting "not VERIFIED". The block passes when it

- names a test: a `#[test]` function in crates/ or a `def test_*` in tools/tests. A name with
  at least two underscores counts anywhere in the block; a shorter one must be written as
  `tests::name`, `::name` or "test name"; or
- names a file under tools/ (`tools/<path>.py` or `.sh`) that exists; or
- sits inside a `#[test]` function, or directly above one: that function is the check.

It fails when it names none of these, and also when it names a `tools/` file or a
`tests::name` that does not exist (a renamed or deleted check).

This proves that a check *exists*. It does not prove that the check runs in CI (image-gated
tests skip), that it passes, or that it compares the tagged value with firmware evidence.

Existing violations are in `tools/verified-baseline.txt`, one `path :: item :: problem` line
each, which may only shrink: a violation that is not listed fails, a listed line that no longer
happens fails, and with `--base SHA` (pull requests) a line added to the file fails.

Usage: check_verified.py [--base SHA] [--write-baseline] [--list]
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASELINE_REL = "tools/verified-baseline.txt"

TAG = re.compile(r"(?<![\w-])VERIFIED(?![\w-])")
NEGATED = re.compile(r"\b(?:not|never|no longer)(?: yet| been)? `?VERIFIED", re.IGNORECASE)
TOOL_PATH = re.compile(r"(?<![\w/.])tools/[\w./-]*\w\.(?:py|sh)\b")
MARKED = re.compile(r"(?:\btests::(?:\w+::)*|::|\btests? `?)([a-z][a-z0-9_]*)")
CITED = re.compile(r"\btests::(?:\w+::)*([a-z][a-z0-9_]*)\b(?!::)")
WORD = re.compile(r"[a-z][a-z0-9_]*")
TEST_ATTR = re.compile(r"#\[test\]")
FN = re.compile(r"\bfn\s+(\w+)")
MOD = re.compile(r"\bmod\s+(\w+)")
PY_TEST = re.compile(r"^\s*def (test_\w+)", re.MULTILINE)
ITEM = re.compile(r"\b(fn|const|static|struct|enum|union|type|mod|trait|impl|macro_rules!)\s+(\w+)")
FIELD = re.compile(r"^(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:(?!:)")

# Comments, strings and char literals, in one pass so that `//` inside a string is not a comment.
TOKEN = re.compile(
    r"""(?P<line>//[^\n]*)
    |(?P<block>/\*.*?\*/)
    |(?P<str>(?<![A-Za-z0-9_])b?r(?P<h>\#*)".*?"(?P=h)|"(?:\\.|[^"\\])*"|'(?:\\[^'\n]+|[^\\'\n])')
    """,
    re.VERBOSE | re.DOTALL,
)


@dataclass(frozen=True)
class Block:
    line: int  # first line, 1 based
    end: int  # last line
    text: str  # comment text, markers removed
    trailing: bool
    module_doc: bool


def split_source(src: str) -> tuple[list[str], dict[int, str]]:
    """Return (code lines with comments and literals blanked, {line number: comment text})."""
    comments: dict[int, str] = {}

    def blank(m: re.Match[str]) -> str:
        if m.lastgroup == "line":
            comments[src.count("\n", 0, m.start()) + 1] = m.group("line")
        return re.sub(r"[^\n]", " ", m.group(0))

    return TOKEN.sub(blank, src).split("\n"), comments


def comment_blocks(code: list[str], comments: dict[int, str]) -> list[Block]:
    """Group comment lines. A trailing comment starts a block that pure comment lines extend."""
    blocks: list[Block] = []
    done = 0
    for start in sorted(comments):
        if start <= done:
            continue
        end = start
        while end + 1 in comments and not code[end].strip():
            end += 1
        done = end
        parts = [re.sub(r"^//[/!]?\s?", "", comments[n]) for n in range(start, end + 1)]
        trailing = bool(code[start - 1].strip())
        module_doc = comments[start].startswith("//!")
        blocks.append(Block(start, end, " ".join(parts), trailing, module_doc))
    return blocks


def test_spans(code: list[str]) -> list[tuple[int, int, int, str]]:
    """(first attribute line, fn line, closing brace line, name) of every `#[test]` function."""
    text = "\n".join(code)
    spans = []
    for attr in TEST_ATTR.finditer(text):
        fn = FN.search(text, attr.end())
        if not fn:
            continue
        brace = text.find("{", fn.end())
        depth, pos = 0, max(brace, 0)
        for pos in range(brace, len(text)):
            depth += {"{": 1, "}": -1}.get(text[pos], 0)
            if depth == 0:
                break

        def line_of(i: int) -> int:
            return text.count("\n", 0, i) + 1

        spans.append((line_of(attr.start()), line_of(fn.start()), line_of(pos), fn.group(1)))
    return spans


def inside_test(block: Block, code: list[str], spans: list[tuple[int, int, int, str]]) -> bool:
    if any(first <= block.line <= last for first, _, last, _ in spans):
        return True
    # Directly above: only attributes and blank lines between the block and `#[test]`.
    n = block.end + 1
    while n <= len(code) and (not code[n - 1].strip() or code[n - 1].strip().startswith("#[")):
        if any(first == n for first, *_ in spans):
            return True
        n += 1
    return False


def anchor(block: Block, code: list[str]) -> str:
    """The item a block documents: stable when lines move, unlike a line number."""
    if block.module_doc:
        return "//!"
    n = block.line - 1 if block.trailing else block.end
    while n < len(code) and (not code[n].strip() or code[n].strip().startswith("#")):
        n += 1
    line = code[n].strip() if n < len(code) else ""
    if m := ITEM.search(line):
        return f"{m[1]} {m[2]}"
    if m := FIELD.match(line):
        return f"field {m[1]}"
    return " ".join(line.split())[:60] or "end of file"


def problems(text: str, root: Path, tests: set[str], known: set[str]) -> list[str]:
    """What is wrong with one block that is not covered by an enclosing test."""
    out = []
    paths = set(TOOL_PATH.findall(text))
    out += [f"missing {p}" for p in sorted(paths) if not (root / p).is_file()]
    cited = set(CITED.findall(text))
    out += [
        f"missing tests::{n}"
        for n in sorted(cited - tests - known)
        # `tests::name_*` cites a family of tests by their common prefix.
        if not (n.endswith("_") and any(t.startswith(n) for t in tests))
    ]
    if out:
        return out
    # Every cited `tests::x` exists here, so a `tests::` citation of a test or family is a check.
    if paths or set(MARKED.findall(text)) & tests or any(n.endswith("_") for n in cited):
        return []
    if any(w.count("_") >= 2 and w in tests for w in WORD.findall(text)):
        return []
    return ["no check named"]


def is_tag(text: str) -> bool:
    return len(TAG.findall(text)) > len(NEGATED.findall(text))


def scan(root: Path) -> tuple[list[tuple[str, int, str]], int]:
    """Return ([(baseline key, line, path)], number of tag blocks)."""
    sources = {}
    tests: set[str] = set()
    known: set[str] = set()  # module and helper fn names that `tests::x` may also point to
    for path in sorted((root / "crates").rglob("*.rs")):
        if "target" in path.relative_to(root).parts:
            continue
        code, comments = split_source(path.read_text(encoding="utf-8", errors="replace"))
        spans = test_spans(code)
        rel = path.relative_to(root).as_posix()
        sources[rel] = (code, comments, spans)
        tests.update(name for *_, name in spans)
        joined = "\n".join(code)
        known.update(MOD.findall(joined))
        known.update(FN.findall(joined))
        known.add(path.stem)
    for path in (root / "tools" / "tests").glob("test_*.py"):
        tests.update(PY_TEST.findall(path.read_text(encoding="utf-8")))

    found: list[tuple[str, int, str]] = []
    total = 0
    for rel, (code, comments, spans) in sources.items():
        for block in comment_blocks(code, comments):
            if not is_tag(block.text):
                continue
            total += 1
            if inside_test(block, code, spans):
                continue
            for problem in problems(block.text, root, tests, known):
                key = f"{rel} :: {anchor(block, code)} :: {problem}"
                found.append((key, block.line, rel))
    return found, total


def parse_baseline(text: str) -> Counter[str]:
    return Counter(s for line in text.splitlines() if (s := line.strip()) and s[0] != "#")


def format_baseline(keys: list[str]) -> str:
    head = (
        "# VERIFIED tags that name no existing check (tools/check_verified.py).\n"
        "# This file may only shrink: fix the tag, then delete its line.\n"
    )
    return head + "".join(f"{k}\n" for k in sorted(keys))


def check(found: list[tuple[str, int, str]], baseline: Counter[str]) -> list[str]:
    errors = []
    left = Counter(baseline)
    for key, line, rel in found:
        if left[key] > 0:
            left[key] -= 1
        else:
            errors.append(f"new violation at {rel}:{line}: {key.split(' :: ', 1)[1]}")
    errors += [
        f"stale baseline line (fixed or moved, delete it from {BASELINE_REL}): {key}"
        for key in sorted(+left)
    ]
    return errors


def growth(base: Counter[str], head: Counter[str]) -> list[str]:
    return [f"line added to {BASELINE_REL}: {key}" for key in sorted(head - base)]


def baseline_at(root: Path, sha: str) -> Counter[str] | None:
    """The baseline at `sha`, or None when that commit has no baseline file yet."""
    subprocess.run(["git", "cat-file", "-e", f"{sha}^{{commit}}"], cwd=root, check=True)
    shown = subprocess.run(
        ["git", "show", f"{sha}:{BASELINE_REL}"], cwd=root, capture_output=True, encoding="utf-8"
    )
    return parse_baseline(shown.stdout) if shown.returncode == 0 else None


def main(argv: list[str] | None = None, root: Path = ROOT) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument("--base", help="fail if the baseline gained lines since this commit")
    ap.add_argument("--write-baseline", action="store_true", help="rewrite the baseline")
    ap.add_argument("--list", action="store_true", help="print every violation")
    args = ap.parse_args(argv)

    found, total = scan(root)
    path = root / BASELINE_REL
    if args.write_baseline:
        path.write_text(format_baseline([k for k, *_ in found]), encoding="utf-8")
    baseline = parse_baseline(path.read_text(encoding="utf-8")) if path.exists() else Counter()
    if args.list:
        for key, line, _ in found:
            print(f"{line}: {key}")
    errors = check(found, baseline)
    if args.base and (old := baseline_at(root, args.base)) is not None:
        errors += growth(old, baseline)
    if errors:
        print("VERIFIED tag gate failed (.agents/rules/provenance-in-code.md):")
        for e in errors:
            print(f"  - {e}")
        return 1
    print(
        f"VERIFIED tag gate OK: {total} tag blocks, {len(found)} baselined violations. "
        "This shows that a named check exists, not that it runs, passes or is meaningful."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
