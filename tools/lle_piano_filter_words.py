#!/usr/bin/env python3
"""Which piano filter words the firmware loads, against the ones the native core would play
(`ns4-pflt`).

For each program of a `lle_full_census.py` work directory with a piano, the LLE plays its note and
the sample DSP's coefficient block of each piano layer is read (`LAYER_BLOCK`: section 0
then sections 1..11, 7 words apart, 5 coefficients each). Section 0 is compared with the
de-emphasis row of the file's header byte `0xB5`, sections 1..11 with the ROM rows of the OS image,
and the row's number with the mode the core picks from the file class and the stored `kEq`.

    python tools/lle_piano_filter_words.py --work W --lle-dir DIR --code bank0_CODE.bin \\
        --bin target/release --out words.csv

OS v1.66 only (the row table address). Numbers only leave the run (D20, D128).

Provenance: VERIFIED addresses as in `piano-timbre-gain.md` s7.1; the core's maps are mirrored
from `piano/timbre_gain.rs` and `piano/timbre_filter/`, checked by
`tools/tests/test_lle_piano_filter_words.py`.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import struct
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import lle_full_census as census

BLOCK, LAYER_STEP, SECTION, SECTIONS = 0xB2073, 0xA8, 7, 12
#: Coefficient block of piano layer A and B. VERIFIED (run): the ARM plays layer B on its third
#: piano core (`sound_bind::PianoLayer`), and that core's words land in block 2; block 1 stays flat
#: (`piano-filter-gap.md` s2).
LAYER_BLOCK = (0, 2)
ROW_TABLE, ROW_WORDS, MODES = 0x2AE850, 55, 27
CLAV_MODES = (0x0, 0x1, 0x4, 0x5, 0x8, 0x9, 0xC, 0xF)
#: Header byte `0xB5` of a `.npno` to the five words of section 0 (`piano-deemphasis.md`).
SECTION0 = {
    0: (0x3F800000, 0, 0, 0, 0),
    1: (0x3EBACD9F, 0, 0x3F229931, 0, 0x80000000),
    2: (0x3E86CB53, 0, 0x3F3C9A56, 0, 0x80000000),
}
CLASS_AT, ROW_AT = 0x44, 0xB5


def core_mode(cls: int, raw: int) -> int:
    """The mode the native core plays for file class `cls` and stored `kEq` `raw` (0 = none)."""
    if cls == 4:
        return CLAV_MODES[raw & 7]
    if cls in (2, 3):
        return 0x12 + raw % 6 if raw % 6 else 0
    pick = raw & 3
    if pick == 1 and cls in (5, 6):
        return 0x19
    return (0, 0x10, 0x11, 0x12)[pick]


def rom_rows(code: bytes) -> list[tuple[int, ...]]:
    return [
        struct.unpack_from(f"<{ROW_WORDS}I", code, ROW_TABLE + 4 * ROW_WORDS * mode)
        for mode in range(MODES)
    ]


def block_of(layer: int) -> int:
    """Address of the coefficient block of piano layer `layer` (0 = A, 1 = B)."""
    return BLOCK + LAYER_STEP * LAYER_BLOCK[layer]


def probes(layer: int) -> list[str]:
    at = block_of(layer)
    return [f"smp:{at + SECTION * k:#x}:5" for k in range(SECTIONS)]


def probe_words(output: str) -> dict[int, list[int]]:
    """`{address: words}` of the `probe` lines of `lle_engine_run`."""
    found = {}
    for line in output.splitlines():
        if line.startswith("probe smp:"):
            address = int(line.split()[1].split(":")[1].split("+")[0], 16)
            found[address] = [int(w, 16) for w in line.split("last [")[1].rstrip("]").split()]
    return found


def judge(words: list[int], rows: list[tuple[int, ...]], cls: int, b5: int, raw: int) -> dict:
    """`words` are the 60 coefficient words of one layer block, section by section."""
    body = tuple(words[5:])
    modes = [m for m, row in enumerate(rows) if row == body]
    want = core_mode(cls, raw)
    return {
        "class": cls,
        "row_byte": b5,
        "keq": raw,
        "core_mode": f"{want:#x}",
        "firmware_modes": " ".join(f"{m:#x}" for m in modes),
        "section0_equal": int(tuple(words[:5]) == SECTION0.get(b5)),
        "timbre_equal": int(rows[want] == body),
    }


def layers_of(row: dict, decoded: dict) -> list[tuple[int, str, int]]:
    """`(layer, .npno, kEq)` of the pianos the oracle binds."""
    index = 0 if row["piano_layer"] == "A" else 1
    found = [(index, row["piano"])]
    if row.get("piano_second"):
        found.append((1, row["piano_second"]))
    piano = decoded["piano"]
    return [(n, f, piano["layer_a" if n == 0 else "layer_b"]["timbre_raw"]) for n, f in found]


def run_program(row: dict, ns: argparse.Namespace, rows: list[tuple[int, ...]]) -> list[dict]:
    text = subprocess.run(
        [str(ns.bin / "ns4"), "inspect", row["dry_program"], "--json"],
        check=True, capture_output=True, text=True,
    ).stdout  # fmt: skip
    layers = layers_of(row, find_piano(json.loads(text[text.index("{") :])))
    world = ns.work / "words" / row["slug"]
    census.build_world(world, ns.lle_dir, row, "dry")
    cmd = [str(ns.bin / "lle_engine_run"), "--dir", str(world)]
    cmd += census.oracle_config(row, "dry")
    for layer, _, _ in layers:
        for probe in probes(layer):
            cmd += ["--probe", probe]
    run = subprocess.run(
        cmd, env=census.oracle_env(row, dict(os.environ)), capture_output=True, text=True
    )
    found = probe_words(run.stdout)
    out = []
    for layer, npno, raw in layers:
        head = Path(npno).read_bytes()[: ROW_AT + 1]
        start = block_of(layer)
        words = [w for k in range(SECTIONS) for w in found.get(start + SECTION * k, [])]
        base = {"slug": row["slug"], "layer": "AB"[layer]}
        if run.returncode != 0 or len(words) != 5 * SECTIONS:
            out.append(base | {"status": "failed"})
            continue
        out.append(base | {"status": "ok"} | judge(words, rows, head[CLASS_AT], head[ROW_AT], raw))
    return out


def find_piano(node: object) -> dict:
    """The decoded program under whichever key `ns4 inspect --json` wraps it in."""
    if isinstance(node, dict):
        if "piano" in node and "layer_a" in node["piano"]:
            return node
        for value in node.values():
            found = find_piano(value)
            if found:
                return found
    return {}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--lle-dir", type=Path, required=True)
    ap.add_argument("--code", type=Path, required=True, help="bank0_CODE.bin of OS v1.66")
    ap.add_argument("--bin", type=Path, default=Path("target/release"))
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--out", type=Path, required=True)
    ns = ap.parse_args(argv)
    ns.work, ns.bin = ns.work.resolve(), ns.bin.resolve()
    rows = rom_rows(ns.code.read_bytes())
    programs = [r for r in census.load_index(ns.work) if r.get("piano")]
    with ThreadPoolExecutor(ns.jobs) as pool:
        results = [x for xs in pool.map(lambda r: run_program(r, ns, rows), programs) for x in xs]
    columns = ["slug", "layer", "status", "class", "row_byte", "keq", "core_mode"]
    columns += ["firmware_modes", "section0_equal", "timbre_equal"]
    with ns.out.open("w", newline="", encoding="utf-8") as f:
        writer = csv.DictWriter(f, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
    ok = [r for r in results if r["status"] == "ok"]
    print(
        f"layers {len(results)}, read {len(ok)}, "
        f"section 0 equal {sum(r['section0_equal'] for r in ok)}, "
        f"timbre rows equal {sum(r['timbre_equal'] for r in ok)}"
    )
    return 0 if len(ok) == len(results) else 1


if __name__ == "__main__":
    sys.exit(main())
