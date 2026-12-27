#!/usr/bin/env python3
"""Compare the DSP words a key makes the ARM send in `lle_engine_run` with a capture script.

Two `--dump-msgs` directories of equal length (with and without the key) give the words the key
adds: run minus idle, as a multiset of `(word, value)`, which removes the periodic writes. The
capture is a `PASS W1 W2` script (`tools/arm_org_stream.py`); a capture message the key did not
add counts as periodic when the idle run sends the same pair.
Result: `docs/research/lla2-note-words.md`.

    python tools/lle_msg_compare.py --run KEY_DIR --idle IDLE_DIR --node pno1 \
        --capture docs/research/data/org-system-key1-pno1.script

Output is counts and addresses only (D20, D128).
"""

from __future__ import annotations

import argparse
import re
from collections import Counter
from pathlib import Path

MSG = re.compile(r"--msg (\d+):(0x[0-9a-fA-F]+)=(0x[0-9a-fA-F]+)")
# ASSUMED (analysis choice): the key-down messages are those within this many passes of the first
# added one; in the measured runs they all share one pass and the release comes 36 passes later.
DOWN_PASSES = 20

Msg = tuple[int, int, int]


def read_dump(path: Path) -> list[Msg]:
    """`(pass, word, value)` of one node's `--dump-msgs` file."""
    found = MSG.findall(path.read_text(encoding="utf-8"))
    return [(int(p), int(w, 16), int(v, 16)) for p, w, v in found]


def read_script(path: Path) -> list[Msg]:
    """`(pass, word, value)` of a `PASS W1 W2` message script; `#` starts a comment."""
    out = []
    for line in path.read_text(encoding="utf-8").splitlines():
        f = line.split("#")[0].split()
        if len(f) == 3:
            out.append((int(f[0]), int(f[1], 16), int(f[2], 16)))
    return out


def added(run: list[Msg], idle: list[Msg]) -> list[Msg]:
    """The messages of `run` that the idle run does not account for, in order."""
    left = Counter((w, v) for _, w, v in idle)
    out = []
    for p, w, v in run:
        if left[(w, v)]:
            left[(w, v)] -= 1
        else:
            out.append((p, w, v))
    return out


def compare(run: list[Msg], idle: list[Msg], capture: list[Msg]) -> dict[str, int]:
    """Counts of the key-down messages of the run against the capture."""
    new = added(run, idle)
    if not new:
        raise ValueError("the run adds no message to the idle run")
    down = [m for m in new if m[0] < new[0][0] + DOWN_PASSES]
    a = Counter((w, v) for _, w, v in down)
    b = Counter((w, v) for _, w, v in capture)
    left = b - a
    periodic = {(w, v) for _, w, v in idle}
    words_a, words_b = {w for w, _ in a}, {w for w, _ in b}
    return {
        "run_down": len(down),
        "run_later": len(new) - len(down),
        "capture": len(capture),
        "same_word_and_value": sum((a & b).values()),
        "capture_left_periodic": sum(n for m, n in left.items() if m in periodic),
        "capture_left_other": sum(n for m, n in left.items() if m not in periodic),
        "words_only_in_run": len(words_a - words_b),
        "words_only_in_capture": len({w for w, v in left if (w, v) not in periodic} - words_a),
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--run", type=Path, required=True, help="--dump-msgs directory with the key")
    ap.add_argument("--idle", type=Path, required=True, help="same length without a key")
    ap.add_argument("--node", default="pno1")
    ap.add_argument("--capture", type=Path, required=True, help="PASS W1 W2 script")
    args = ap.parse_args(argv)
    result = compare(
        read_dump(args.run / f"{args.node}.msgs"),
        read_dump(args.idle / f"{args.node}.msgs"),
        read_script(args.capture),
    )
    for key, value in result.items():
        print(f"{key}: {value}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
