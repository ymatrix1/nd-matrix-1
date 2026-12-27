#!/usr/bin/env python3
"""The stored layer focus of a program, checked against the firmware's own recall (ns4-6c08).

Each section block stores a focus before the layer enables of each scene, in the order of the
firmware parameter registry (`docs/research/arm-edit-params.csv`: `LayerFocus*_I`,
`LayerEnable*_I`, `LayerFocus*_II`, `LayerEnable*_II`). The firmware copies it into the focus word
of the section table (`docs/research/engine-routing.md` section 7). This tool reads the bits of
factory programs and, with the unpacked firmware, recalls each program and compares the words:

    C=target/fw_unpacked
    python tools/arm_program_focus.py decode "<backup>.ns4b"
    python tools/arm_program_focus.py recall "<backup>.ns4b" $C/bank0_CODE.bin \\
        $C/bank0_SRAM.bin --eeprom target/oled/eeprom.bin --out focus.json --jobs 3 \\
        "Bank A/B3 Chords n Solo"
    python tools/arm_program_focus.py check "<backup>.ns4b" focus.json

`--eeprom` is made by `arm_store.py store` (derived data under `target/`, never committed). One
recall takes a few minutes of CPU. `decode` and `check` need no firmware.
"""

from __future__ import annotations

import argparse
import json
import sys
import zipfile
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import arm_program_load as apl
import arm_program_routing as apr

# VERIFIED (run, `recall` + `check`, docs/research/layer-focus.md): section block payload offset,
# focus width in bits, and the block bit of the scene I and scene II focus.
FOCUS_BITS = {
    "organ": (apr.ORGAN, 1, (8, 11)),
    "piano": (apr.PIANO, 1, (8, 11)),
    "synth": (apr.SYNTH, 2, (8, 13)),
}
SCENE_WORDS = (apl.SCENE_A, apl.SCENE_B)
# Offset of the focus inside a `(enable, mask, focus)` triple of the section table.
FOCUS_WORD = 2


def focus_bits(payload: bytes) -> dict[str, list[int]]:
    """`{section: [scene I focus, scene II focus]}` of an 820-byte program payload."""
    return {
        name: [apr.read_bits(payload, base * 8 + bit, width) for bit in bits]
        for name, (base, width, bits) in FOCUS_BITS.items()
    }


def table_focus(words: dict[str, list[int]]) -> dict[str, list[int]]:
    """The same pair read from the 9 words per section of the firmware's section table."""
    return {name: [w[s + FOCUS_WORD] for s in SCENE_WORDS] for name, w in words.items()}


def view_focus(words: dict[str, list[int]]) -> dict[str, int]:
    """The focus of the live view (the active scene)."""
    return {name: w[apl.VIEW + FOCUS_WORD] for name, w in words.items()}


def programs(backup: Path) -> dict[str, bytes]:
    """`{"Bank A/Name": file bytes}` of every program of a `.ns4b` backup."""
    with zipfile.ZipFile(backup) as z:
        return {
            n.removeprefix("Program/").removesuffix(".ns4p"): z.read(n)
            for n in sorted(z.namelist())
            if n.endswith(".ns4p")
        }


def live_focus(stored: int, mask: int) -> int:
    """The focus the view shows: the stored layer when it is on, else the lowest layer on.

    VERIFIED: view refresh `0xC00F8AB4..0xC00F8BE4` (disassembly; `check` on the recalled views).
    """
    mask = apl.view_mask(mask)
    return stored if mask >> stored & 1 else (mask & -mask).bit_length() - 1


def expected_view(payload: bytes) -> dict[str, int]:
    """The scene I view focus of every section."""
    masks = apr.scene_views(payload)[0]
    return {s: live_focus(pair[0], masks[s][1]) for s, pair in focus_bits(payload).items()}


def census(files: dict[str, bytes]) -> dict[str, dict[str, int]]:
    """Per section and scene: how often each `mask/focus` pair is stored."""
    count: dict[str, Counter[str]] = {}
    for data in files.values():
        payload = data[apr.HEADER : apr.HEADER + 820]
        views = apr.scene_views(payload)
        for name, pair in focus_bits(payload).items():
            for scene, focus in enumerate(pair):
                mask = views[scene][name][1]
                key = f"{name} {'I' if scene == 0 else 'II'}"
                count.setdefault(key, Counter())[f"{mask}/{focus}"] += 1
    return {k: dict(sorted(v.items())) for k, v in sorted(count.items())}


def check(files: dict[str, bytes], results: dict[str, dict]) -> list[str]:
    """Mismatches between the file bits and the recalled words (empty = all equal)."""
    problems = []
    for name, got in results.items():
        payload = files[name][apr.HEADER : apr.HEADER + 820]
        want = focus_bits(payload)
        if got["table"] != want:
            problems.append(f"{name}: table {got['table']} file {want}")
        live = expected_view(payload)
        if got["view"] != live:
            problems.append(f"{name}: view {got['view']} want {live}")
    return problems


def recall(job: tuple) -> tuple[str, dict]:  # pragma: no cover - needs the local firmware
    """Boot with the program in the Store record and read the section table it recalls."""
    name, program, image, sram, eeprom, ticks = job
    import arm_screens as sc
    import arm_zones as az

    session = sc.Session(image, sram)
    stem = name.rsplit("/", 1)[-1][:23]
    session.load_eeproms(apl.build_image(eeprom.read_bytes(), program, stem))
    session.boot()
    session.run(ticks)
    emu = session.emu
    words = apl.section_words(emu.read32, az.setup_object(emu))
    return name, {"table": table_focus(words), "view": view_focus(words)}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("decode").add_argument("backup", type=Path)
    c = sub.add_parser("check")
    c.add_argument("backup", type=Path)
    c.add_argument("results", type=Path)
    r = sub.add_parser("recall")
    r.add_argument("backup", type=Path)
    r.add_argument("image", type=Path)
    r.add_argument("sram", type=Path)
    r.add_argument("name", nargs="+", help='"Bank A/B3 Shade"')
    r.add_argument("--eeprom", type=Path, required=True)
    r.add_argument("--out", type=Path, required=True)
    r.add_argument("--jobs", type=int, default=3)
    r.add_argument("--ticks", type=int, default=300)
    ns = ap.parse_args(argv)
    files = programs(ns.backup)
    if ns.cmd == "decode":
        print(json.dumps(census(files), indent=1))
        return 0
    if ns.cmd == "recall":  # pragma: no cover - needs the local firmware
        jobs = [(n, files[n], ns.image, ns.sram, ns.eeprom, ns.ticks) for n in ns.name]
        done: dict[str, dict] = {}
        with ProcessPoolExecutor(ns.jobs) as pool:
            for name, res in pool.map(recall, jobs):
                done[name] = res
                ns.out.write_text(json.dumps(done, indent=1) + "\n")
                print(name, res, flush=True)
        results = done
    else:
        results = json.loads(ns.results.read_text())
    problems = check(files, results)
    for p in problems:
        print("MISMATCH", p)
    print(f"{len(results)} programs, {len(problems)} mismatches")
    return int(bool(problems))


if __name__ == "__main__":
    sys.exit(main())
