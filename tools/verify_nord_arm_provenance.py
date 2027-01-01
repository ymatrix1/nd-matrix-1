#!/usr/bin/env python3
"""Verify provenance tags in crates/nord-arm/src/ against the v1.66 ARM image.

Every checked value is parsed from the Rust source (code or doc comment); the script holds no
firmware value and never prints firmware words or disassembly (D20, D128). Values are checked where
the code uses them, by decoding instruction fields.

Usage:
    uv run python tools/verify_nord_arm_provenance.py [--code bank0_CODE.bin]

`--code` defaults to `NS4_ARM_CODE_166` or `NS4_ARM_CODE`, else
`target/fw_unpacked/bank0_CODE.bin`. The V168 table is only compared with the recorded address map
in the repository, which always runs. Without the image it prints SKIP and exits 0 (1 under
`NS4_REQUIRE_IMAGES=1`); a wrong explicit `--code` exits 2.
"""

from __future__ import annotations

import argparse
import csv
import os
import re
import struct
import sys
from pathlib import Path

import arm_layout

ROOT = Path(__file__).resolve().parents[1]
NORD_ARM_SRC = ROOT / "crates" / "nord-arm" / "src" / "machine"
DEFAULT_CODE = ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"
ADDR_CSV = ROOT / "docs" / "research" / "data" / "arm-addr-v166-v168.csv"
LOAD_BASE = 0xC000_0000

Result = tuple[str, bool, str]


def _parse_int(token: str) -> int:
    return int(token.replace("_", ""), 0)


def _find_const_int(src: str, name: str) -> int:
    m = re.search(rf"const\s+{re.escape(name)}\s*:\s*u32\s*=\s*([0-9A-Fa-fx_]+)\s*;", src)
    if not m:
        raise ValueError(f"const {name} not found")
    return _parse_int(m.group(1))


def parse_layout_block(src: str, const_name: str) -> dict[str, object]:
    m = re.search(
        rf"pub\s+const\s+{re.escape(const_name)}\s*:\s*Layout\s*=\s*Layout\s*\{{(.*?)\}};",
        src,
        re.DOTALL,
    )
    if not m:
        raise ValueError(f"Layout::{const_name} not found")
    body = m.group(1)
    out: dict[str, object] = {}
    addrs: dict[str, int] = {}

    for key in ("version", "image_len", "image_hash"):
        km = re.search(rf"\b{key}\s*:\s*(0x[0-9A-Fa-f_]+|\d[\d_]*)\s*,", body)
        if not km:
            raise ValueError(f"{const_name}.{key} not found")
        out[key] = _parse_int(km.group(1))

    im = re.search(r"\binit_array\s*:\s*\[([^\]]+)\]", body)
    if not im:
        raise ValueError(f"{const_name}.init_array not found")
    out["init_array"] = [_parse_int(x.strip()) for x in im.group(1).split(",") if x.strip()]

    for fm in re.finditer(r"\b([a-z0-9_]+)\s*:\s*(0x[0-9A-Fa-f_]+)\s*,", body):
        k, v = fm.group(1), _parse_int(fm.group(2))
        if k != "image_hash":
            addrs[k] = v

    for tm in re.finditer(
        r"\b([a-z0-9_]+)\s*:\s*\(\s*(0x[0-9A-Fa-f_]+)\s*,\s*(0x[0-9A-Fa-f_]+)\s*\)\s*,",
        body,
    ):
        prefix = tm.group(1)
        addrs[f"{prefix}_start"] = _parse_int(tm.group(2))
        addrs[f"{prefix}_end"] = _parse_int(tm.group(3))

    out["addrs"] = addrs
    return out


def parse_autoselect(src: str) -> dict[str, object]:
    """`AUTOSELECT`, and the probe address and accepted values its doc comment names."""
    m = re.search(r"((?:^///[^\n]*\n)+)pub const AUTOSELECT\s*:[^=]+=\s*\[([^\]]+)\]", src, re.M)
    if not m:
        raise ValueError("const AUTOSELECT not found")
    doc = " ".join(line[3:].strip() for line in m[1].splitlines())
    pairs = [
        (_parse_int(a), _parse_int(b)) for a, b in re.findall(r"\(\s*(\w+)\s*,\s*(\w+)\s*\)", m[2])
    ]
    probe = re.search(r"ARM probe \(`(0x[0-9A-Fa-f]+)`\)", doc)
    listed = {}
    for key, lead in (
        ("manufacturer", "manufacturer"),
        ("device", "device byte"),
        ("family", "family byte at `0xE` of"),
    ):
        lm = re.search(rf"{lead} ((?:`?0x[0-9A-Fa-f]+`?(?:, | or )?)+)", doc)
        if not lm:
            raise ValueError(f"accepted {key} values not found")
        listed[key] = {int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]+", lm[1])}
    if not probe:
        raise ValueError("probe address not found")
    return {"pairs": pairs, "probe": int(probe[1], 16), "listed": listed}


def parse_constants(src_dir: Path = NORD_ARM_SRC) -> dict[str, object]:
    def read(name: str) -> str:
        return (src_dir / name).read_text(encoding="utf-8")

    known, uart = read("layout/known.rs"), read("uart.rs")
    return {
        "v166": parse_layout_block(known, "V166"),
        "v168": parse_layout_block(known, "V168"),
        "init_entry": _find_const_int(read("layout/discover.rs"), "INIT_ENTRY"),
        "autoselect": parse_autoselect(read("flash_dev.rs")),
        "uart2_base": _find_const_int(uart, "UART2_BASE"),
        "uart2_irq": _find_const_int(uart, "UART2_IRQ"),
    }


def fnv1a64(data: bytes) -> int:
    h = 0xCBF2_9CE4_8422_2325
    for b in data:
        h ^= b
        h = (h * 0x100_0000_01B3) & 0xFFFF_FFFF_FFFF_FFFF
    return h


def check_addr_csv(consts: dict, csv_path: Path) -> list[Result]:
    """V168 against the recorded map (consistency only: no v1.68 image)."""
    with csv_path.open(encoding="utf-8") as f:
        addr_map = {
            int(r["v166"], 16): int(r["v168"], 16)
            for r in csv.DictReader(f)
            if r["v166"] and r["v168"]
        }
    v166, v168 = consts["v166"]["addrs"], consts["v168"]["addrs"]
    bad = [n for n, a in v166.items() if addr_map.get(a) != v168.get(n)]
    return [("v168_matches_recorded_map", not bad, f"names={len(v166)}, differ={bad[:3]}")]


def field_name(name: str) -> str:
    """Rust tuple field halves (`wait_loop_start`) -> the anchor names (`wait_start`)."""
    return re.sub(r"_(?:range|loop)_(start|end)$", r"_\1", name)


def check_layout(consts: dict, code: bytes) -> list[Result]:
    v166 = consts["v166"]
    table = {field_name(n): a for n, a in v166["addrs"].items()}
    table.update({f"init_array{i}": a for i, a in enumerate(v166["init_array"])})
    found = arm_layout.discover(code).found
    differ = sorted(n for n in set(table) | set(found) if table.get(n) != found.get(n))
    entry = consts["init_entry"]
    return [
        ("v166_image_len", len(code) == v166["image_len"], f"len={len(code)}"),
        ("v166_image_hash", fnv1a64(code) == v166["image_hash"], "fnv1a64"),
        ("v166_addresses", not differ, f"fields={len(table)}, differ={differ[:4]}"),
        (
            "init_entry_heads_init_array",
            entry == v166["init_array"][0] == found.get("init_array0"),
            f"entry={entry:#010x}",
        ),
    ]


class Arm:
    """Field decoder for the few ARM forms the use-site checks need."""

    def __init__(self, code: bytes) -> None:
        self.code = code
        self.words = struct.unpack_from(f"<{len(code) // 4}I", code)

    def literal(self, i: int) -> tuple[int, int] | None:
        """`(rd, value)` when word `i` is a PC relative `LDR`."""
        w = self.words[i]
        if w & 0x0F7F0000 != 0x051F0000:
            return None
        at = 4 * i + 8 + (w & 0xFFF if w & 0x00800000 else -(w & 0xFFF))
        if not 0 <= at <= len(self.code) - 4:
            return None
        return (w >> 12) & 15, struct.unpack_from("<I", self.code, at)[0]

    def imm(self, i: int) -> int:
        """The rotated immediate of a data processing word."""
        w = self.words[i]
        rot = ((w >> 8) & 15) * 2
        return ((w & 255) >> rot | (w & 255) << (32 - rot)) & 0xFFFF_FFFF

    def cmp_imm(self, i: int) -> tuple[int, int] | None:
        """`(rn, value)` of `CMP{cond} rn, #value`."""
        if self.words[i] & 0x0FF0F000 != 0x03500000:
            return None
        return (self.words[i] >> 16) & 15, self.imm(i)

    def beq_target(self, i: int) -> int | None:
        w = self.words[i]
        if w & 0xFF000000 != 0x0A000000:
            return None
        off = w & 0xFFFFFF
        return i + 2 + off - (1 << 24 if off & 0x800000 else 0)


def check_uart(consts: dict, code: bytes) -> list[Result]:
    """Every load of the UART2 base is followed by `mov rN, #irq` and both stored at +0 and +4."""
    arm = Arm(code)
    base, irq = consts["uart2_base"], consts["uart2_irq"]
    good = []
    for i in range(len(arm.words) - 8):
        lit = arm.literal(i)
        if not lit or lit[1] != base:
            continue
        window = arm.words[i + 1 : i + 7]
        movs = [
            (w >> 12) & 15
            for j, w in enumerate(window, i + 1)
            if w & 0x0FFF0000 == 0x03A00000 and arm.imm(j) == irq
        ]
        stores = {
            ((w >> 12) & 15, w & 0xFFF): (w >> 16) & 15
            for w in window
            if w & 0x0FF00000 == 0x05800000
        }
        obj = stores.get((lit[0], 0))
        good.append(obj is not None and any(stores.get((r, 4)) == obj for r in movs))
    return [("uart2_driver_object", bool(good) and all(good), f"loads={len(good)}")]


def probe_values(arm: Arm, probe: int) -> dict:
    """What the flash probe at `probe` accepts: read offsets and compared values."""
    start, rest = divmod(probe - LOAD_BASE, 4)
    if rest or not 0 <= start < len(arm.words) or arm.words[start] & 0x0FFF4000 != 0x092D4000:
        return {}  # the address must be the routine's entry
    end = next(
        (j for j in range(start + 1, len(arm.words)) if arm.words[j] & 0x0FFF4000 == 0x092D4000),
        len(arm.words),
    )
    calls = [j for j in range(start, end) if arm.words[j] & 0x0FFFFFF0 == 0x012FFF30]

    def read_offset(j: int) -> int | None:
        """Offset of the read called at `j` (virtual slot `+28`, offset in `r1`), else None."""
        before = range(max(start, j - 5), j)
        if not any(arm.words[k] & 0x0FF00FFF == 0x0590001C for k in before):
            return None
        for k in reversed(before):
            w = arm.words[k]
            if w & 0x0FFFF000 == 0x03A01000:
                return arm.imm(k)
            if w & 0x0FFFFFF0 == 0x01A01000:  # `mov r1, rN`: 0 where `cmp rN, #0; beq` led here
                zeroed = any(
                    arm.cmp_imm(m) == (w & 15, 0)
                    and (t := arm.beq_target(m + 1)) is not None
                    and j - 60 < t < j
                    for m in range(start, end - 1)
                )
                return 0 if zeroed else None
        return None

    def moved_to(j: int) -> int:
        """Register the result of the call at `j` is copied to, else `r0`."""
        for k in range(j + 1, min(j + 8, end)):
            if arm.words[k] & 0x0FFF0FFF == 0x01A00000:
                return (arm.words[k] >> 12) & 15
        return 0

    def span(j: int) -> range:
        return range(j + 1, next((c for c in calls if c > j), end))

    def compared(j: int, reg: int) -> set[int]:
        return {c[1] for k in span(j) if (c := arm.cmp_imm(k)) and c[0] == reg}

    reads = [(j, o) for j in calls if (o := read_offset(j)) is not None]
    out: dict = {}
    # The autoselect sequence: offset 0, then 1, then 0xE and 0xF, in consecutive reads.
    for (a, oa), (b, ob), (c, oc), (d, od) in zip(reads, reads[1:], reads[2:], reads[3:]):
        if oa != 0 or not compared(a, 0):
            continue
        family_reg = moved_to(c)
        values: dict[int, set[int]] = {}
        for k in span(d):
            # `cmp high, #0; cmpeq family, #value`
            cmp, high = arm.cmp_imm(k), arm.cmp_imm(k - 1)
            if not cmp or cmp[0] != family_reg or arm.words[k] >> 28 or not high or high[1]:
                continue
            branch = next((t for m in (k + 1, k + 2) if (t := arm.beq_target(m)) is not None), None)
            at = k + 2 if branch is None else branch  # the last family falls through
            values[cmp[1]] = {
                x[1] for m in range(at, min(at + 3, end)) if (x := arm.cmp_imm(m)) and x[0] == 0
            }
        out = {
            "offsets": (oa, ob, oc, od),
            "manufacturer": compared(a, 0),
            "device": compared(b, 0),
            "family": set(values),
            "last": values,
        }
        break
    return out


def check_autoselect(consts: dict, code: bytes) -> list[Result]:
    a = consts["autoselect"]
    got = probe_values(Arm(code), a["probe"])
    if not got:
        return [("autoselect_listed", False, "no probe sequence"), ("autoselect_pairs", False, "")]
    keys = ("manufacturer", "device", "family")
    wrong = [k for k in keys if a["listed"][k] != got[k]]
    pairs = dict(a["pairs"])
    ok = tuple(k for k, _ in a["pairs"]) == got["offsets"]
    if ok:
        mfr, dev, fam, last = got["offsets"]
        ok = (
            pairs[mfr] in got["manufacturer"]
            and pairs[dev] in got["device"]
            and pairs[last] in got["last"].get(pairs[fam], set())
        )
    counts = {k: len(got[k]) for k in keys}
    return [
        ("autoselect_listed", not wrong, f"counts={counts}, differ={wrong}"),
        ("autoselect_pairs", ok, f"offsets={got['offsets']}"),
    ]


def run_code(consts: dict, code: bytes) -> list[Result]:
    return check_layout(consts, code) + check_uart(consts, code) + check_autoselect(consts, code)


def default_code() -> Path:
    env = os.environ.get("NS4_ARM_CODE_166") or os.environ.get("NS4_ARM_CODE")
    return Path(env) if env else DEFAULT_CODE


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--code", help="Path to v1.66 bank0_CODE.bin")
    args = ap.parse_args(argv)
    if args.code is not None and not Path(args.code).is_file():
        print(f"ERROR: --code file not found: {args.code}", file=sys.stderr)
        return 2

    consts = parse_constants()
    results = check_addr_csv(consts, ADDR_CSV)
    path = Path(args.code) if args.code else default_code()
    absent = not path.is_file()
    if not absent:
        results += run_code(consts, path.read_bytes())
    for name, ok, detail in results:
        print(f"{'PASS' if ok else 'FAIL'}  {name}: {detail}")
    if absent:
        print("SKIP: v1.66 bank0_CODE.bin absent, image checks not run")
    failed = sum(not ok for _, ok, _ in results)
    print(f"SUMMARY: passed={len(results) - failed}, failed={failed}, skipped={int(absent)}")
    required = os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1"
    return 1 if failed or (absent and required) else 0


if __name__ == "__main__":
    raise SystemExit(main())
