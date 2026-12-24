#!/usr/bin/env python3
"""The order of the FX chain stages, as the ARM links them (compressor position).

`lle_golden --wav DIR` with `NS4_LLE_BOOT_POOLS=1` (D312) lets the ARM install the FX stages of the
recalled program and writes every post of each chip to `DIR/pno-key_<ticks>_fx<core>_posts.txt`
(`pass dm word value`). A stage record starts at its routine pointer: `+1` input bus, `+2` state
block, `+3` link (the next stage's dispatcher pointer, `0x20` above its routine word). This tool
prints one chain per head record. `0x1231CF` is the amp / EQ container (three slot calls).

    python tools/fx_stage_order.py DIR/pno-key_1500 [--script fx1.script]

With the script, `sharc-fxlive FX/core1_sram.bin --core 1 --script-flat fx1.script --calls-at PC`
counts the calls of a routine in one pass over the installed chains.

Method and results: `docs/research/fx-compressor-validate.md`. Numbers and addresses only.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

#: stage window of the FX cores (`docs/research/fx-dsp-map.md` s3)
STAGES = range(0xB63E0, 0xB6520)
#: short-word code addresses of the FX image
CODE = range(0x120000, 0x126000)
#: VERIFIED routine addresses (`docs/research/fx-chain-install.md` s2, `0x1231CF`: this tool's note)
NAMES = {0x1231CF: "AMP_EQ", 0x120630: "COMP", 0x1206B0: "DELAY", 0x1208AF: "DELAY",
         0x120AB5: "DELAY"}  # fmt: skip
#: offset of the dispatcher pointer above the routine word of a record (`fx-oracle-live.md` s2)
DISPATCH = 0x20


def posted_words(text: str) -> dict[int, int]:
    """Last value per DM word of a `_posts.txt` file (header and short lines are skipped)."""
    words: dict[int, int] = {}
    for line in text.splitlines():
        part = line.split()
        if len(part) >= 3 and part[0] != "pass":
            words[int(part[1], 16)] = int(part[2], 16)
    return words


def flat_script(words: dict[int, int]) -> str:
    """The last posted words as a `sharc-fxlive --script-flat` file (all before pass 0)."""
    return "".join(f"0 {a:#x} {v:#010x}\n" for a, v in words.items())


def chains(words: dict[int, int]) -> list[tuple[int, list[tuple[int, int]]]]:
    """`(input bus, [(routine, state block), ...])` for every head record, in record order."""
    fns = {a: v for a, v in words.items() if a in STAGES and v in CODE}
    linked = {words.get(a + 3, 0) - DISPATCH for a in fns}
    out = []
    for head in sorted(a for a in fns if a not in linked):
        a, seen, stages = head, set(), []
        while a in fns and a not in seen:
            seen.add(a)
            stages.append((fns[a], words.get(a + 2, 0)))
            a = words.get(a + 3, 0) - DISPATCH
        out.append((words.get(head + 1, 0), stages))
    return out


def describe(stages: list[tuple[int, int]]) -> str:
    """`NAME[state] -> ...`; unnamed routines keep their address."""
    return " -> ".join(f"{NAMES.get(fn, hex(fn))}[{state:x}]" for fn, state in stages)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("prefix", help="DIR/pno-key_<ticks>")
    ap.add_argument("--script", type=Path, help="also write core 1's words as a flat script")
    args = ap.parse_args(argv)
    if args.script:
        posts = Path(f"{args.prefix}_fx1_posts.txt").read_text()
        args.script.write_text(flat_script(posted_words(posts)))
    for core in (1, 2):
        path = Path(f"{args.prefix}_fx{core}_posts.txt")
        if not path.exists():
            print(f"fx{core}: no {path.name}")
            continue
        for bus, stages in chains(posted_words(path.read_text())):
            print(f"fx{core} bus {bus:#x}: {describe(stages)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
