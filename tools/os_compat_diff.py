#!/usr/bin/env python3
"""Reproduce the v1.66 against v1.68 checks of `docs/research/os-1-68-compat.md`.

The inputs are two directories written by `ns4 inspect <container> --verify --unpack DIR`. Output
is counts, offsets, addresses and string labels only (D20, D128).

Usage:
    python tools/os_compat_diff.py strings OLD NEW
    python tools/os_compat_diff.py words OLD NEW
    python tools/os_compat_diff.py roms OLD NEW
    uv run --with capstone python tools/os_compat_diff.py list DIR START END
    uv run --with unicorn --with capstone python tools/os_compat_diff.py layer DIR
"""

from __future__ import annotations

import argparse
import re
import struct
from collections import Counter
from collections.abc import Iterable
from pathlib import Path

CODE_BASE = 0xC000_0000
CODE_END = 0xC060_0000
#: instructions decoded before `START`, so constants held in callee saved registers are known
LOOKBACK = 0x600

#: name: (v1.66 file offset, v1.68 file offset, size) in `bank0_CODE.bin` (piano-timbre-gain.md)
ROMS = {
    "filter rows": (0x2AE850, 0x2AEBB8, 5940),
    "level table G": (0x2A1A08, 0x2A1D70, 244),
    "stroke position": (0x2A1D5C, 0x2A20C4, 44),
    "gain S": (0x2A1D94, 0x2A20FC, 0x1600),
    "gain T1": (0x2A3394, 0x2A36FC, 0x1600),
    "gain T2": (0x2A4994, 0x2A4CFC, 0x1600),
}


def strings(blob: bytes) -> set[str]:
    """NUL terminated printable ASCII strings of at least 5 characters."""
    return {m.decode() for m in re.findall(rb"([ -~]{5,})\x00", blob)}


def cstring(code: bytes, address: int) -> str | None:
    """The NUL terminated ASCII string at a `bank0_CODE` address, if there is one."""
    off = address - CODE_BASE
    if not 0 <= off < len(code):
        return None
    m = re.match(rb"([ -~]{1,64})\x00", code[off : off + 65])
    return m.group(1).decode() if m else None


def word_diff(old: bytes, new: bytes) -> list[tuple[int, int, int]]:
    """`(offset, old word, new word)` of every differing little endian word."""
    if len(old) != len(new):
        raise ValueError(f"sizes differ: {len(old)} / {len(new)}")
    pairs = zip(struct.iter_unpack("<I", old), struct.iter_unpack("<I", new), strict=True)
    return [(4 * i, a, b) for i, ((a,), (b,)) in enumerate(pairs) if a != b]


def non_pointers(diff: Iterable[tuple[int, int, int]]) -> list[int]:
    """Offsets whose old or new word is not an address in `bank0_CODE`."""
    return [o for o, a, b in diff if not all(CODE_BASE <= w < CODE_END for w in (a, b))]


def list_entries(
    insns: Iterable[tuple[int, str, str]], code: bytes, start: int, end: int
) -> tuple[int | None, dict[int, str | None]]:
    """Count (`[obj]`) and strings (`[obj + 4 + 4 i]`) stored into the list object built in
    `start..=end`, from `(address, mnemonic, operands)`. The object is what the last `bl` returned.

    A linear walk: it follows `mov`, literal `ldr` and `str` only, which is all these setups use.
    """
    regs: dict[str, object] = {}
    count: int | None = None
    entries: dict[int, str | None] = {}
    obj: object = None
    for address, mnemonic, ops in insns:
        parts = [p.strip() for p in ops.split(",")]
        if mnemonic == "bl":
            for r in ("r1", "r2", "r3", "ip", "lr"):
                regs.pop(r, None)
            regs["r0"] = marker = ("object", address)
            if start <= address <= end:
                obj = marker
            continue
        literal = re.fullmatch(r"\w+, \[pc, #(-?(?:0x)?[0-9a-f]+)\]", ops)
        if mnemonic == "ldr" and literal:
            off = address + 8 + int(literal.group(1), 0) - CODE_BASE
            regs[parts[0]] = struct.unpack_from("<I", code, off)[0]
        elif mnemonic == "mov" and parts[1].startswith("#"):
            regs[parts[0]] = int(parts[1][1:], 0)
        elif mnemonic == "mov":
            regs[parts[0]] = regs.get(parts[1])
        elif mnemonic == "str":
            store = re.fullmatch(r"\w+, \[(\w+)(?:, #((?:0x)?[0-9a-f]+))?\]", ops)
            if not store or obj is None or regs.get(store.group(1)) != obj:
                continue
            offset = int(store.group(2) or "0", 0)
            value = regs.get(parts[0])
            if offset == 0:
                count = value if isinstance(value, int) else None
            else:
                text = cstring(code, value) if isinstance(value, int) else None
                entries[(offset - 4) // 4] = text
        elif not mnemonic.startswith(("cmp", "b", "push", "pop")):
            regs.pop(parts[0], None)
    return count, entries


def cmd_list(directory: Path, start: int, end: int) -> None:  # pragma: no cover - needs capstone
    import capstone

    code = (directory / "bank0_CODE.bin").read_bytes()
    md = capstone.Cs(capstone.CS_ARCH_ARM, capstone.CS_MODE_ARM)
    first = start - LOOKBACK
    blob = code[first - CODE_BASE : end + 4 - CODE_BASE]
    md.skipdata = True
    insns = ((i.address, i.mnemonic, i.op_str) for i in md.disasm(blob, first))
    count, entries = list_entries(insns, code, start, end)
    print(f"count {count}")
    for index in sorted(entries):
        print(f"{index}: {entries[index]}")


def cmd_layer(directory: Path) -> None:  # pragma: no cover - needs unicorn and an image
    import arm_boot as boot

    emu = boot._fresh(directory / "bank0_CODE.bin", directory / "bank0_SRAM.bin")
    ctx = boot.build_edit_registry(emu)
    emu.write32(boot.REGISTRY_GLOBAL + 0x1C, ctx)
    layer = boot.construct_organ_layer(emu)
    for limit in (0x320, 0x400):
        ids = boot.subscribed_ids(emu, layer, limit)
        print(f"limit {limit:#x}: {len(ids)} ids, last {ids[-1]:#x}")
    for off in range(0xC0, 0xD4, 4):
        print(f"layer+{off:#x} = {emu.read32(layer + off):#x}")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="command", required=True)
    for name in ("strings", "words", "roms"):
        p = sub.add_parser(name)
        p.add_argument("old", type=Path)
        p.add_argument("new", type=Path)
    p = sub.add_parser("list")
    p.add_argument("dir", type=Path)
    p.add_argument("start", type=lambda s: int(s, 0))
    p.add_argument("end", type=lambda s: int(s, 0))
    sub.add_parser("layer").add_argument("dir", type=Path)
    ns = ap.parse_args(argv)
    if ns.command == "list":
        cmd_list(ns.dir, ns.start, ns.end)
    elif ns.command == "layer":
        cmd_layer(ns.dir)
    elif ns.command == "strings":
        old, new = (strings((d / "bank0_CODE.bin").read_bytes()) for d in (ns.old, ns.new))
        print(f"only old: {sorted(old - new)}")
        print(f"only new: {sorted(new - old)}")
    elif ns.command == "words":
        for name in ("bank0_ARM0.bin", "bank0_SRAM.bin"):
            old, new = (ns.old / name).read_bytes(), (ns.new / name).read_bytes()
            diff = word_diff(old, new)
            deltas = Counter(b - a for _, a, b in diff)
            differing = sum(x != y for x, y in zip(old, new, strict=True))
            print(f"{name}: {len(diff)} words ({differing} bytes) differ")
            print("  deltas:", ", ".join(f"{d:+#x} x{n}" for d, n in deltas.most_common()))
            print(f"  words that are not bank0_CODE addresses: {non_pointers(diff)}")
            if len(diff) <= 8:
                for off, a, b in diff:
                    print(f"  {off:#x}: {a:#x} -> {b:#x}")
    else:
        old, new = ((d / "bank0_CODE.bin").read_bytes() for d in (ns.old, ns.new))
        for name, (a, b, size) in ROMS.items():
            same = old[a : a + size] == new[b : b + size] and len(old[a : a + size]) == size
            print(f"{name}: {a:#x} / {b:#x} ({size} B) identical={same}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
