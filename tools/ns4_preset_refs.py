#!/usr/bin/env python3
"""Check the program preset references against the preset names of a backup.

Each program stores the name hash of the Organ, Piano and Synth presets its sections were loaded
from (`cbin/preset_refs.rs`). This reads them at the bit positions used there and counts how many
equal the hash of a preset file of the same backup.

    python tools/ns4_preset_refs.py "<backup>.ns4b"
"""

from __future__ import annotations

import argparse
import sys
import zipfile
from pathlib import Path, PurePosixPath

HEADER = 48
# section: (preset extension, position bit, name hash bits)
SECTIONS = {
    "organ": (".ns4o", 50, (60,)),
    "piano": (".ns4n", 92, (102, 134)),
    "synth": (".ns4y", 170, (180, 212, 244)),
}


def name_hash(stem: str) -> int:
    """`nord_name_hash`: MurmurHash2 over big-endian words, seed = length, 0 becomes 1."""
    m, mask = 0x5BD1E995, 0xFFFFFFFF
    data = stem.encode()
    h = len(data)
    words = len(data) // 4
    for i in range(words):
        k = int.from_bytes(data[4 * i : 4 * i + 4], "big") * m & mask
        k ^= k >> 24
        h = (h * m & mask) ^ (k * m & mask)
    rem = data[4 * words :]
    if rem:
        for i in range(len(rem) - 1, 0, -1):
            h ^= rem[i] << (8 * i)
        h = (h ^ rem[0]) * m & mask
    h ^= h >> 13
    h = h * m & mask
    h ^= h >> 15
    return h or 1


def bits(payload: bytes, at: int, width: int) -> int:
    shift = len(payload) * 8 - at - width
    return (int.from_bytes(payload, "big") >> shift) & ((1 << width) - 1)


def check(entries: dict[str, bytes]) -> dict[str, list[tuple[int, int]]]:
    """Per section and hash slot: `(programs with a hash, programs whose hash names a preset)`."""
    names = {
        ext: {name_hash(PurePosixPath(n).stem) for n in entries if n.endswith(ext)}
        for ext, _, _ in SECTIONS.values()
    }
    programs = [d[HEADER:] for n, d in entries.items() if n.endswith(".ns4p")]
    out = {}
    for section, (ext, _, hashes) in SECTIONS.items():
        out[section] = []
        for at in hashes:
            stored = [h for p in programs if (h := bits(p, at, 32))]
            out[section].append((len(stored), sum(h in names[ext] for h in stored)))
    return out


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("backup", type=Path)
    args = p.parse_args(argv)
    exts = (".ns4p", ".ns4o", ".ns4n", ".ns4y")
    with zipfile.ZipFile(args.backup) as z:
        entries = {n: z.read(n) for n in z.namelist() if n.endswith(exts)}
    for section, slots in check(entries).items():
        for layer, (stored, matched) in zip("ABC", slots, strict=False):
            print(f"{section} {layer}: {matched} of {stored} hashes name a preset of the backup")
    return 0


if __name__ == "__main__":
    sys.exit(main())
