#!/usr/bin/env python3
"""Check that the ARM messages of an LLE run land on words that exist in the receiving image.

Bean `ns4-llab` criterion 1 (`docs/research/lle-image-checks.md` s5). Input: the exported DSP
images (`tools/ns4_dsp_images.py`) and one or more `lle_engine_run --dump-msgs` directories. A
word "exists" when a data or zero-fill block of the loader stream covers it:

* FX, PNO, ORG (`tools/ns4_dsp_ldr.py`): DM word `w` is byte `0x28000000 + 4 w` of core 1 or
  `0x28800000 + 4 w` of core 2; a store into the L2 window is data word `byte >> 2`, checked
  against the blocks of both core sections;
* SY, SMP (`tools/ns4_dsp_raw.py`): data and zero-fill blocks carry DM word addresses. The
  first word of a pair is `[opcode:4 | address:28]` (`docs/research/sy-smp-audio.md` s2): a
  non-zero opcode calls a handler and names no word, and opcode 0 at `0x04000000` or above is a
  store into an external bank, which no image holds. Both are counted, not checked.

    python tools/lle_msg_words.py --images .reference/dsp MSGDIR [MSGDIR ...]
    python tools/lle_msg_words.py --images .reference/dsp --matrix MSGDIR [MSGDIR ...]

`--matrix` also counts the words of every node that fall outside every other node's image, to
show whether the check can tell the comm assignments apart.

Output is counts and addresses only (D20, D128). Exit 1 when a word lies outside every block.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_dsp_ldr as ldr
import ns4_dsp_raw as raw

#: node name of `lle_engine_run` to (image file, core section; None for a raw image)
NODES = {
    "fx1": ("dsp_image_0_FX.bin", 1),
    "fx2": ("dsp_image_0_FX.bin", 2),
    "pno1": ("dsp_image_1_PNO.bin", 1),
    "pno2": ("dsp_image_1_PNO.bin", 2),
    "org1": ("dsp_image_2_ORG.bin", 1),
    "org2": ("dsp_image_2_ORG.bin", 2),
    "sy": ("dsp_image_3_SY1SY2.bin", None),
    "smp": ("dsp_image_4_SMP.bin", None),
}
CORE_BASE = {1: 0x2800_0000, 2: 0x2880_0000}
L2_WORDS = range(0x2000_0000 >> 2, 0x2800_0000 >> 2)
MSG = re.compile(r"--msg \d+:(0x[0-9a-fA-F]+)=")

Spans = list[tuple[int, int]]

#: First external bank of the SY and SMP address field. VERIFIED: `periph/smpflash.rs` `BANK1`.
EXTERNAL_BASE = 0x0400_0000
ADDRESS_MASK = 0x0FFF_FFFF


def split_pair_words(words: set[int]) -> tuple[set[int], set[int], set[int]]:
    """SY / SMP first words as `(internal DM words, external stores, commands)`."""
    commands = {x for x in words if x >> 28}
    external = {x for x in words - commands if x & ADDRESS_MASK >= EXTERNAL_BASE}
    return words - commands - external, external, commands


def raw_spans(blocks: list[raw.Block]) -> Spans:
    """DM word spans of the data and zero-fill blocks of a raw image."""
    return [
        (b.address, b.address + b.count)
        for b in blocks
        if b.tag == raw.DATA or (b.tag == raw.ZERO and b.address < 0x10_0000)
    ]


def ldr_spans(cores: list[list[ldr.Block]], core: int) -> tuple[Spans, Spans]:
    """`(internal DM word spans of `core`, L2 byte spans of both cores)`."""
    kinds = (ldr.DATA, ldr.ZERO)
    base = CORE_BASE[core]
    internal = [
        ((b.address - base) // 4, (b.address - base + b.count) // 4)
        for b in cores[core - 1]
        if b.kind in kinds and b.address >> 24 == ldr.INTERNAL_TOP
    ]
    l2 = [
        (b.address, b.address + b.count)
        for section in cores
        for b in section
        if b.kind in kinds and b.address >> 24 == ldr.L2_TOP
    ]
    return internal, l2


def covered(spans: Spans, x: int) -> bool:
    return any(a <= x < e for a, e in spans)


def outside(words: set[int], internal: Spans, l2: Spans) -> list[int]:
    """Words of `words` that no block covers, ascending."""
    return sorted(
        w for w in words if not (covered(l2, 4 * w) if w in L2_WORDS else covered(internal, w))
    )


def spans_for(images: Path, node: str) -> tuple[Spans, Spans]:
    name, core = NODES[node]
    data = (images / name).read_bytes()
    if core is None:
        return raw_spans(raw.parse_blocks(data)[0]), []
    return ldr_spans(ldr.split_cores(ldr.parse_blocks(data)[0]), core)


def message_words(text: str) -> list[int]:
    """The DM word of every `--msg PASS:WORD=VALUE` line."""
    return [int(m, 16) for m in MSG.findall(text)]


def checked(node: str, words: set[int]) -> set[int]:
    """The words of `node`'s messages that have to exist in its image."""
    return split_pair_words(words)[0] if NODES[node][1] is None else words


def matrix(words: dict[str, set[int]], spans: dict[str, tuple[Spans, Spans]]) -> list[str]:
    """One row per node with messages: its words outside each node's image."""
    rows = ["words\\image " + " ".join(f"{n:>6}" for n in spans)]
    for node, got in words.items():
        if got:
            cells = " ".join(f"{len(outside(checked(node, got), *s)):6}" for s in spans.values())
            rows.append(f"{node:11} {cells}")
    return rows


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--images", type=Path, required=True)
    ap.add_argument("--matrix", action="store_true", help="also check against every image")
    ap.add_argument("msgs", type=Path, nargs="+")
    args = ap.parse_args(argv)
    bad = total = 0
    print("node  messages  words  outside")
    spans = {node: spans_for(args.images, node) for node in NODES}
    all_words: dict[str, set[int]] = {}
    for node in NODES:
        words: set[int] = set()
        count = 0
        for d in args.msgs:
            f = d / f"{node}.msgs"
            if f.exists():
                got = message_words(f.read_text())
                count += len(got)
                words.update(got)
        all_words[node] = words
        if not words:
            print(f"{node:5} {count:9} {0:6} {0:8}")
            continue
        miss = outside(checked(node, words), *spans[node])
        total += count
        bad += len(miss)
        shown = " ".join(f"0x{w:x}" for w in miss[:12])
        print(f"{node:5} {count:9} {len(words):6} {len(miss):8}  {shown}".rstrip())
        if NODES[node][1] is None:
            _, external, commands = split_pair_words(words)
            ops = sorted({x >> 28 for x in commands})
            print(f"      external stores {len(external)}, commands {len(commands)} opcodes {ops}")
    if total == 0:
        print("no messages found")
        return 2
    if args.matrix:
        print("\n".join(matrix(all_words, spans)))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
