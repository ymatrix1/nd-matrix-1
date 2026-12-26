#!/usr/bin/env python3
"""The tail filter selector of the factory multisamples (`docs/research/sample-deemphasis.md` s2).

`scan` counts `\\0stk` payload byte `+0x37` over every stroke of the backup. `check` binds every
multisample to one SAMPLE program in `lle_engine_run`, reads the coefficient pair the ARM sends to
the SY (`DM(0x92420 / 0x92421)`) and compares it with that byte; it also lists every byte of the
other chunks that would predict the pair.

    uv run python tools/nsmp4_tail_census.py scan --backup BK.ns4b
    uv run python tools/nsmp4_tail_census.py check --backup BK.ns4b --lle-dir DIR \\
        --program PROGRAM.ns4p --work W

`DIR` is the image directory of `lle_full_census.py`, `PROGRAM` a factory program with a sample on
layer A (`Acoustic Guitar`). `W` holds vendor data: keep it out of the repository (D20, D128).
Output is numbers only.
"""

from __future__ import annotations

import argparse
import collections
import shutil
import struct
import subprocess
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_full_census as fc
import lle_tiers

STK = b"\x00stk"
TAIL_OFFSET = 0x37
#: Selector to `(DM 0x92420, DM 0x92421)` (the ARM literal pool `0xC01E23B8..0xC01E23C8`).
PAIRS = {0: (0, 0xBF800000), 1: (0x3F2F8A09, 0xBEA0EBEE), 2: (0x3F128F5C, 0xBEDAE148)}
TICKS = 1800
#: The only failure `check` accepts: the sample has no zone for the test note, so the oracle cannot
#: play it (`lle_engine_run --sample`).
NO_ZONE = "no zone for note"
#: Offsets searched in each chunk, and the most distinct values a selector byte may take.
SEARCH_BYTES = 200
SEARCH_VALUES = 8


def chunks(data: bytes) -> list[tuple[bytes, bytes]]:
    """`(tag, payload)` of an `.nsmp4` (big endian chunk headers from `0x3C`)."""
    at, out = 0x3C, []
    while at + 12 <= len(data):
        size = struct.unpack_from(">I", data, at + 8)[0]
        out.append((data[at : at + 4], data[at + 12 : at + 12 + size]))
        at += 12 + size
    return out


def selectors(data: bytes) -> list[int]:
    """The selector of every stroke."""
    return [p[TAIL_OFFSET] for tag, p in chunks(data) if tag == STK and len(p) > TAIL_OFFSET]


def scan(samples: list[bytes]) -> dict:
    """Stroke counts per selector and the instruments that hold more than one."""
    per = [selectors(s) for s in samples]
    return {
        "instruments": len(samples),
        "strokes": dict(sorted(collections.Counter(v for s in per for v in s).items())),
        "mixed": sum(len(set(s)) > 1 for s in per),
    }


def sent_pair(msgs: str) -> tuple[int, int] | None:
    """The first words sent to `0x92420` and `0x92421` in a `--dump-msgs` SY file."""
    got: dict[int, int] = {}
    for line in msgs.splitlines():
        _, _, message = line.rpartition(":")
        address, sep, value = message.partition("=")
        if sep and int(address, 16) in (0x92420, 0x92421):
            got.setdefault(int(address, 16), int(value, 16))
    return (got[0x92420], got[0x92421]) if len(got) == 2 else None


def predicting_bytes(rows: list[tuple[bytes, tuple[int, int]]]) -> list[tuple[str, int]]:
    """`(chunk, offset)` whose byte determines the pair over `(sample, pair)` rows (first chunk of
    each tag, at most `SEARCH_VALUES` distinct values)."""
    firsts = []
    for data, pair in rows:
        first: dict[bytes, bytes] = {}
        for tag, payload in chunks(data):
            first.setdefault(tag, payload)
        firsts.append((first, pair))
    found = []
    for tag in sorted(set.intersection(*(set(f) for f, _ in firsts))) if firsts else []:
        length = min(SEARCH_BYTES, *(len(f[tag]) for f, _ in firsts), SEARCH_BYTES)
        for offset in range(length):
            seen: dict[int, set] = {}
            for first, pair in firsts:
                seen.setdefault(first[tag][offset], set()).add(pair)
            if len(seen) <= SEARCH_VALUES and all(len(v) == 1 for v in seen.values()):
                found.append((tag.decode("ascii", "replace").strip("\0"), offset))
    return found


def run_one(exe: Path, lle_dir: Path, program: Path, sample: Path, work: Path):
    """`(pair, error)` with `sample` bound to `program`: the pair the ARM sends (`None` when it sent
    none) and, for a run that failed, the end of its stderr."""
    row = {"slug": sample.stem, "engines": ["sample"], "fx": "", "sample": str(sample)}
    row["program"] = str(program)
    world, msgs = work / f"world-{sample.stem}", work / f"msgs-{sample.stem}"
    fc.build_world(world, lle_dir, row, "wet")
    args = fc.oracle_config(row, "wet")
    args[args.index("--ticks") + 1] = str(TICKS)
    cmd = [str(exe), "--dir", str(world), *args, "--dump-msgs", str(msgs), *lle_tiers.flags()]
    r = subprocess.run(cmd, capture_output=True, text=True, timeout=fc.TIMEOUT_S, check=False)
    sy = msgs / "sy.msgs"
    pair = sent_pair(sy.read_text()) if r.returncode == 0 and sy.exists() else None
    error = None if r.returncode == 0 else f"exit {r.returncode}: {r.stderr.strip()[-300:]}"
    shutil.rmtree(world, ignore_errors=True)
    shutil.rmtree(msgs, ignore_errors=True)
    return pair, error


def judge(samples: list[bytes], results: list[tuple]) -> tuple[list[str], bool]:
    """Report lines of the runs and whether every sample was checked (or has no zone) and agrees."""
    sent = [(d, p) for d, (p, _) in zip(samples, results, strict=True) if p]
    agree = sum(PAIRS.get(selectors(d)[0]) == p for d, p in sent)
    no_zone = sum(bool(e) and NO_ZONE in e for _, e in results)
    bad = [
        f"sample {i}: {e or 'ran but sent no pair'}"
        for i, (p, e) in enumerate(results)
        if not p and not (e and NO_ZONE in e)
    ]
    lines = [
        f"multisamples {len(samples)}, with a pair sent {len(sent)}, agree with +0x37 {agree}, "
        f"no zone for the note {no_zone}, failed {len(bad)}",
        *bad,
    ]
    lines.append(f"bytes that determine the pair: {predicting_bytes(sent)}")
    return lines, bool(sent) and agree == len(sent) and not bad


def backup_samples(backup: Path) -> list[bytes]:
    with zipfile.ZipFile(backup) as z:
        return [z.read(n) for n in z.namelist() if n.endswith(".nsmp4")]


def cmd_scan(ns: argparse.Namespace) -> int:
    print(scan(backup_samples(ns.backup)))
    return 0


def cmd_check(ns: argparse.Namespace) -> int:
    samples = backup_samples(ns.backup)
    ns.work.mkdir(parents=True, exist_ok=True)
    paths = []
    for i, data in enumerate(samples):
        paths.append(ns.work / f"{i:03}.nsmp4")
        paths[-1].write_bytes(data)
    exe = (ns.bin / "lle_engine_run").resolve()
    with ThreadPoolExecutor(ns.jobs) as pool:
        results = list(pool.map(lambda p: run_one(exe, ns.lle_dir, ns.program, p, ns.work), paths))
    lines, ok = judge(samples, results)
    print("\n".join(lines))
    return 0 if ok else 1


def parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("scan", help="count the selector over every stroke")
    s.add_argument("--backup", type=Path, required=True)
    s.set_defaults(func=cmd_scan)
    c = sub.add_parser("check", help="compare the selector with the pair the ARM sends")
    c.add_argument("--backup", type=Path, required=True)
    c.add_argument("--lle-dir", type=Path, required=True)
    c.add_argument("--program", type=Path, required=True)
    c.add_argument("--work", type=Path, required=True)
    c.add_argument("--bin", type=Path, default=Path("target/release"))
    c.add_argument("--jobs", type=int, default=4)
    c.set_defaults(func=cmd_check)
    return ap


def main(argv: list[str] | None = None) -> int:
    ns = parser().parse_args(argv)
    return ns.func(ns)


if __name__ == "__main__":
    raise SystemExit(main())
