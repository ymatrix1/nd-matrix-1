#!/usr/bin/env python3
"""Verify provenance-tagged constants in crates/nord-lle/src/ against local LLE and OS v1.66 dumps.

Every checked value is parsed from the Rust source (code or doc comment); the script holds no
firmware literal and writes no firmware bytes (D20, D128). ARM addresses are checked where the code
uses them, by decoding instruction fields, not by looking for the value somewhere in the image.

Usage:
    uv run python tools/verify_nord_lle_provenance.py
    uv run python tools/verify_nord_lle_provenance.py --lle-dir PATH --fw-dir PATH

`--lle-dir` defaults to `NS4_LLE_DIR`, else `.reference/lle166` (layout of
`tools/gated_ci.py::build_images`). `--fw-dir` (bank0_CODE.bin and bank1_CODE.bin) defaults to the
directory of `NS4_ARM_CODE_166` or `NS4_ARM_CODE`, else `target/fw_unpacked`. Without the data it
prints SKIP and exits 0 (1 under `NS4_REQUIRE_IMAGES=1`); a wrong explicit flag exits 2.
"""

from __future__ import annotations

import argparse
import collections
import json
import os
import re
import struct
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
NORD_LLE_SRC = ROOT / "crates" / "nord-lle" / "src"

DEFAULT_LLE_DIR = ROOT / ".reference" / "lle166"
DEFAULT_FW_DIR = ROOT / "target" / "fw_unpacked"
LLE_FILES = ("boot_log.jsonl",) + tuple(
    f"{chip}/{name}"
    for chip in ("FX", "PNO", "ORG")
    for name in ("core1_sram.bin", "core2_sram.bin", "core1_l2.bin")
)
FW_FILES = ("bank0_CODE.bin", "bank1_CODE.bin")

ARM_CODE_BASE = 0xC000_0000


def parse_rust_int(token: str) -> int:
    """Parse a Rust integer literal (decimal, hex, binary, octal, with underscores)."""
    clean = token.strip().replace("_", "")
    # Remove optional trailing numeric type suffix (u8, u32, u64, usize, i32, ...)
    clean = re.sub(r"[ui](8|16|32|64|128|size)$", "", clean)
    return int(clean, 0)


def parse_const_int(src: str, name: str) -> int:
    """Extract an integer `const NAME: <type> = <expr>;` directly from Rust source."""
    m = re.search(
        rf"\b(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*([^;]+);",
        src,
    )
    if not m:
        raise ValueError(f"Could not find const {name}")
    expr = m.group(1).strip()
    # Handle simple `1 << n` shift expressions
    shift = re.fullmatch(r"(\d+)\s*<<\s*(\d+)", expr)
    if shift:
        return int(shift.group(1)) << int(shift.group(2))
    return parse_rust_int(expr)


def parse_const_range(src: str, name: str) -> tuple[int, int]:
    """Extract a `std::ops::Range<u32>` constant `START..END` from Rust source."""
    m = re.search(
        rf"\b(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*[^=]+=\s*([^;.]+)\.\.([^;]+);",
        src,
    )
    if not m:
        raise ValueError(f"Could not find range const {name}")
    return parse_rust_int(m.group(1)), parse_rust_int(m.group(2))


def parse_const_str_array(src: str, name: str) -> list[str]:
    """Extract a `const NAME: [&str; N] = ["A", "B", ...];` array from Rust source."""
    m = re.search(
        rf"\b(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\[&str;\s*\d+\]\s*=\s*\[([^\]]+)\];",
        src,
    )
    if not m:
        raise ValueError(f"Could not find string array const {name}")
    return re.findall(r'"([^"]+)"', m.group(1))


def parse_consumers(src: str, name: str = "CONSUMERS") -> list[tuple[str, str, int]]:
    """Extract `const CONSUMERS: [(&str, &str, usize); N] = [("pno2", "PNO", 1), ...];`."""
    m = re.search(
        rf"\b(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\[\(&str,\s*&str,\s*usize\);\s*\d+\]\s*=\s*\[([^\]]+)\];",
        src,
    )
    if not m:
        raise ValueError(f"Could not find tuple array const {name}")
    items = re.findall(r'\("([^"]+)",\s*"([^"]+)",\s*([^)]+)\)', m.group(1))
    return [(dest, d, parse_rust_int(core)) for dest, d, core in items]


def parse_descs(
    l2: bytes,
    l2_base: int,
    start_addr: int,
    end_addr: int,
    core1: int,
    core_span: int,
    wnr: int,
    twod: int,
) -> list[dict[str, Any]]:
    """Parse SPORT DMA descriptors using the same rule as `fw_route::desc::parse`."""

    def core_dm(byte: int) -> tuple[int, int] | None:
        off = byte - core1
        if 0 <= off < 2 * core_span:
            return (off // core_span, (off % core_span) // 4)
        return None

    out: list[dict[str, Any]] = []
    i = (start_addr - l2_base) // 4
    end = min(len(l2) // 4, (end_addr - l2_base) // 4)
    while i < end:
        if i + 7 > len(l2) // 4:
            break
        w = struct.unpack_from("<7I", l2, i * 4)
        ok = (start_addr <= w[0] < end_addr) and (core_dm(w[1]) is not None) and (1 <= w[3] <= 256)
        if not ok:
            i += 1
            continue
        is_2d = (w[2] & twod) != 0
        if is_2d and not (1 <= w[5] <= 256):
            i += 1
            continue
        out.append(
            {
                "at": l2_base + 4 * i,
                "next": w[0],
                "addr": w[1],
                "cfg": w[2],
                "xcnt": w[3],
                "xmod": struct.unpack("<i", struct.pack("<I", w[4]))[0],
                "ycnt": w[5] if is_2d else 1,
                "ymod": struct.unpack("<i", struct.pack("<I", w[6]))[0] if is_2d else 0,
                "is_rx": bool(w[2] & wnr),
                "is_2d": is_2d,
                "core_dm": core_dm(w[1]),
            }
        )
        i += 7 if is_2d else 5
    return out


class Arm:
    """Field decoder for the few ARM forms the use-site checks need."""

    def __init__(self, code: bytes) -> None:
        self.code = code
        self.words = struct.unpack_from(f"<{len(code) // 4}I", code)

    def index(self, addr: int) -> int | None:
        i, rest = divmod(addr - ARM_CODE_BASE, 4)
        return i if rest == 0 and 0 <= i < len(self.words) else None

    def literal(self, i: int) -> tuple[int, int] | None:
        """`(rd, value)` when word `i` is a PC relative `LDR`."""
        w = self.words[i]
        if w & 0x0F7F0000 != 0x051F0000:
            return None
        at = 4 * i + 8 + (w & 0xFFF if w & 0x00800000 else -(w & 0xFFF))
        if not 0 <= at <= len(self.code) - 4:
            return None
        return (w >> 12) & 15, struct.unpack_from("<I", self.code, at)[0]

    def loads(self, value: int, start: int = 0, end: int | None = None) -> list[tuple[int, int]]:
        """`(index, rd)` of every literal load of `value` in `start..end`."""
        out = []
        for i in range(start, len(self.words) if end is None else end):
            lit = self.literal(i)
            if lit and lit[1] == value:
                out.append((i, lit[0]))
        return out

    def imm_load(self, i: int, byte: bool = False) -> tuple[int, int, int] | None:
        """`(rd, rn, offset)` of `LDR{B} rd, [rn, #offset]`."""
        w = self.words[i]
        if w & 0x0FF00000 != (0x05D00000 if byte else 0x05900000):
            return None
        return (w >> 12) & 15, (w >> 16) & 15, w & 0xFFF

    def is_push(self, i: int) -> bool:
        """`STMFD sp!, {..., lr}`."""
        return self.words[i] & 0x0FFF4000 == 0x092D4000

    def function_end(self, i: int, limit: int = 0x400) -> int:
        for j in range(i + 1, min(i + limit, len(self.words))):
            if self.is_push(j):
                return j
        return min(i + limit, len(self.words))

    def is_called(self, i: int) -> bool:
        """Some `BL` of the image targets word `i`."""
        return any(
            w & 0x0F000000 == 0x0B000000 and (j + 2 + (w & 0xFFFFFF) - i) % (1 << 24) == 0
            for j, w in enumerate(self.words)
        )


def layer_table_used(arm: Arm, table: int, slot_list: int, flag: int) -> bool:
    """`table[n]` is loaded, then `[obj + slot_list]` is dereferenced and byte `flag` is read."""
    for i, base in arm.loads(table):
        indexed = any(
            arm.words[j] & 0x0FF00FF0 == 0x07900100 and (arm.words[j] >> 16) & 15 == base
            for j in range(i + 1, min(i + 9, len(arm.words)))
        )
        if not indexed:
            continue
        window = range(i + 1, min(i + 64, len(arm.words) - 1))
        deref = False
        for j in window:
            first = arm.imm_load(j)
            if first and first[2] == slot_list:
                second = arm.imm_load(j + 1)
                deref |= bool(second and second[1] == first[0] and second[2] == 0)
        byte = any((b := arm.imm_load(j, byte=True)) and b[2] == flag for j in window)
        if deref and byte:
            return True
    return False


def loader_matches(arm: Arm, addr: int, manager: int, type_word: int) -> tuple[bool, bool]:
    """`(entry that loads manager, body compares a word with type_word)`."""
    i = arm.index(addr)
    if i is None or not arm.is_push(i):
        return False, False
    end = arm.function_end(i)
    compares = any(
        arm.words[k] & 0x0FF0FFF0 == 0x01500000
        and reg in (arm.words[k] & 15, (arm.words[k] >> 16) & 15)
        for j, reg in arm.loads(type_word, i, end)
        for k in range(j + 1, min(j + 4, end))
    )
    return bool(arm.loads(manager, i, end)), compares


def binder_matches(arm: Arm, addr: int, manager: int) -> bool:
    """A called function that keeps `r0` and `r1`, loads `manager` and stores through `r0`."""
    i = arm.index(addr)
    if i is None or not arm.is_called(i):
        return False
    push = next((j for j in (i, i + 1) if arm.is_push(j)), None)
    if push is None:
        return False
    end = arm.function_end(push)
    head = range(i, min(i + 24, end))
    moved = {}
    for j in head:
        w = arm.words[j]
        if w & 0x0FFF0FF0 == 0x01A00000 and w & 15 in (0, 1):
            moved[w & 15] = (w >> 12) & 15
    if set(moved) != {0, 1} or not arm.loads(manager, i, head.stop):
        return False
    return any(
        arm.words[j] & 0x0FF00FFF == 0x05800000 and (arm.words[j] >> 16) & 15 == moved[0]
        for j in range(i, end)
    )


def ring_base_used(arm: Arm, base: int) -> bool:
    """`base` is loaded and an index shifted right once (two voices per word) is added to it."""
    for i, rd in arm.loads(base):
        for j in range(i + 1, min(i + 12, len(arm.words))):
            w = arm.words[j]
            if w & 0x0FE00FF0 == 0x008000C0 and rd in ((w >> 16) & 15, w & 15):
                return True
    return False


def name_token(text: str) -> str:
    """`FXFX` -> `FX`, `SY1SY2` -> `SY`: digits dropped, a doubled name collapsed."""
    t = re.sub(r"\d", "", text)
    half = len(t) // 2
    return t[:half] if half and t == t[:half] * 2 else t


def name_arrays(bank1: bytes, names: list[str]) -> int:
    """Number of arrays of string pointers in `bank1` that spell `names` in order."""
    words = struct.unpack_from(f"<{len(bank1) // 4}I", bank1)

    def token(w: int) -> str | None:
        at = w - ARM_CODE_BASE
        if not 0 <= at < len(bank1):
            return None
        m = re.match(rb"([A-Z0-9]{2,8})\x00", bank1[at : at + 9])
        return name_token(m[1].decode()) if m else None

    n = len(names)
    return sum(
        1
        for i in range(len(words) - n + 1)
        if token(words[i]) == names[0] and [token(w) for w in words[i : i + n]] == names
    )


def result(file: str, check: str, ok: bool, detail: str) -> dict[str, Any]:
    return {"file": f"crates/nord-lle/src/{file}", "check": check, "ok": ok, "detail": detail}


def doc_counts(src: str) -> dict[str, int]:
    """The per chip message counts written in the `boot_log.rs` doc comment."""
    text = " ".join(re.sub(r"^\s*///\s?", "", line) for line in src.splitlines())
    m = re.search(r"phase `\w+` holds ([\d,]+) messages: (.*?)\.(?: |$)", text)
    if not m:
        raise ValueError("no message counts in boot_log.rs")
    counts = {"total": int(m[1].replace(",", ""))}
    for number, chip in re.findall(r"([\d,]+) ([A-Z]+(?: core \d)?)", m[2]):
        counts[chip] = int(number.replace(",", ""))
    return counts


def check_route(src_dir: Path, lle_dir: Path, fw_dir: Path) -> list[dict[str, Any]]:
    """route.rs names, paths and DM_WORDS; boot_log.rs phase and message counts."""
    src = (src_dir / "route.rs").read_text(encoding="utf-8")
    chip_names = parse_const_str_array(src, "CHIP_NAMES")
    dm_words = parse_const_int(src, "DM_WORDS")
    sys_base = parse_const_int(src, "SYS_BASE")
    core2_base = parse_const_int(src, "CORE2_BASE")
    l2_low = parse_const_int(src, "L2_LOW")
    log_src = (src_dir / "load" / "boot_log.rs").read_text(encoding="utf-8")
    phase = re.search(r'json_field\(l, "phase"\) == Some\("([^"]*)"\)', log_src)
    if not phase:
        raise ValueError("no phase filter in boot_log.rs")

    srams = {
        (chip, c): (lle_dir / chip / f"core{c}_sram.bin").read_bytes()
        for chip in ("FX", "PNO", "ORG")
        for c in (1, 2)
    }
    counts: collections.Counter[str] = collections.Counter()
    bad_path = skipped = max_dm = 0
    matches: collections.Counter[tuple[int, int, str, int]] = collections.Counter()
    with (lle_dir / "boot_log.jsonl").open(encoding="utf-8") as f:
        for line in f:
            r = json.loads(line)
            if r.get("phase") != phase[1]:
                continue
            comm, path, core = int(r["comm"]), int(r["path"]), int(r["core"])
            w1, w2 = int(r["w1"], 16), int(r["w2"], 16)
            counts["total"] += 1
            counts[f"{r['chip']} core {core}" if path == 2 else str(r["chip"])] += 1
            bad_path += path != (2 if comm in (0, 1, 2) else 1)
            if path != 2 or comm not in (0, 1, 2) or l2_low <= w1 < sys_base:
                continue
            dm = (w1 - (core2_base if w1 >= core2_base else sys_base)) // 4
            if dm >= dm_words:
                skipped += 1
                continue
            max_dm = max(max_dm, dm)
            if w2:
                for (chip, c), sram in srams.items():
                    if 4 * dm + 4 <= len(sram) and struct.unpack_from("<I", sram, 4 * dm)[0] == w2:
                        matches[(comm, core, chip, c)] += 1

    def only(comm: int, core: int, chip: str, among: tuple[str, ...]) -> bool:
        own = max(matches[(comm, core, chip, c)] for c in (1, 2))
        return own > max(matches[(comm, core, o, c)] for o in among for c in (1, 2))

    pno1 = matches[(1, 1, "PNO", 1)]
    pno1_other = sum(v for k, v in matches.items() if k[:2] == (1, 1) and k[2:] != ("PNO", 1))
    arrays = name_arrays((fw_dir / "bank1_CODE.bin").read_bytes(), chip_names)
    wanted = doc_counts(log_src)
    total = counts["total"]
    return [
        result("route.rs", "CHIP_NAMES_name_array", arrays == 1, f"{chip_names} arrays={arrays}"),
        result(
            "route.rs",
            "comm_matches_image",
            only(0, 1, "FX", ("PNO", "ORG"))
            and only(0, 2, "FX", ("PNO", "ORG"))
            and pno1 > 0
            and pno1_other == 0,
            f"pno1={pno1} other={pno1_other}",
        ),
        result(
            "route.rs", "paths", total > 0 and bad_path == 0, f"messages={total} bad={bad_path}"
        ),
        result(
            "route.rs",
            "DM_WORDS_bounds",
            total > 0 and skipped == 0,
            f"skipped={skipped} max_dm={max_dm:#x} DM_WORDS={dm_words:#x}",
        ),
        result(
            "load/boot_log.rs",
            "boot_message_counts",
            dict(counts) == wanted,
            f"phase={phase[1]!r} log={dict(counts)}",
        ),
    ]


def l2_descs(src_dir: Path, lle_dir: Path, chip: str, whole: bool = False) -> list[dict[str, Any]]:
    """Descriptors of `chip`'s core 1 L2 image inside `TABLE` (or anywhere with `whole`)."""
    src = (src_dir / "fw_route" / "desc.rs").read_text(encoding="utf-8")
    l2_base = parse_const_int(src, "L2_BASE")
    l2 = (lle_dir / chip / "core1_l2.bin").read_bytes()
    start, end = (l2_base, l2_base + len(l2)) if whole else parse_const_range(src, "TABLE")
    rest = [parse_const_int(src, n) for n in ("CORE1", "CORE_SPAN", "WNR", "TWOD")]
    return parse_descs(l2, l2_base, start, end, *rest)


def check_fw_route(src_dir: Path, lle_dir: Path) -> list[dict[str, Any]]:
    """desc.rs TABLE containment and sy.rs CONSUMERS receive rings."""
    results = []
    for chip in ("FX", "PNO", "ORG"):
        inside = {d["at"] for d in l2_descs(src_dir, lle_dir, chip)}
        outside = [d for d in l2_descs(src_dir, lle_dir, chip, True) if d["at"] not in inside]
        results.append(
            result(
                "fw_route/desc.rs",
                f"TABLE_contains_{chip}",
                bool(inside) and not outside,
                f"inside={len(inside)} outside={len(outside)}",
            )
        )

    sy_src = (src_dir / "fw_route" / "sy.rs").read_text(encoding="utf-8")
    ring_words = 2 * parse_const_int(sy_src, "SLICE")
    listed = sorted((d, core) for _, d, core in parse_consumers(sy_src))
    found = []
    for chip in ("PNO", "ORG"):
        descs = l2_descs(src_dir, lle_dir, chip)
        for core in (0, 1):
            cands = {
                d["at"]: d
                for d in descs
                if not d["is_2d"]
                and d["is_rx"]
                and d["xcnt"] == ring_words
                and d["core_dm"][0] == core
            }
            rings = {
                frozenset((at, d["next"]))
                for at, d in cands.items()
                if d["next"] in cands and cands[d["next"]]["next"] == at and d["next"] != at
            }
            if len(rings) == 1:
                found.append((chip, core))
    results.append(
        result(
            "fw_route/sy.rs",
            "CONSUMERS_rx_rings",
            listed == sorted(found),
            f"ring_words={ring_words} listed={listed} found={found}",
        )
    )
    return results


def check_arm(src_dir: Path, fw_dir: Path) -> list[dict[str, Any]]:
    """sample_bind.rs and live_return.rs addresses at their use sites in bank0_CODE.bin."""
    arm = Arm((fw_dir / "bank0_CODE.bin").read_bytes())
    sb = (src_dir / "sample_bind.rs").read_text(encoding="utf-8")
    table, slot_list, flag, manager, loader, binder, type_word = (
        parse_const_int(sb, n)
        for n in (
            "LAYER_TABLE",
            "SLOT_LIST",
            "FLAG",
            "SAMPLE_MANAGER",
            "SAMPLE_LOADER",
            "SAMPLE_BIND",
            "SAMPLE_TYPE_WORD",
        )
    )
    loads_manager, compares = loader_matches(arm, loader, manager, type_word)
    lr = (src_dir / "live_return.rs").read_text(encoding="utf-8")
    start, end = parse_const_range(lr, "LEVEL_RING")
    voices = re.search(r"\(0\.\.(\d+)\)\.map\(\|record\|", lr)
    if not voices:
        raise ValueError("no record count in live_return.rs")
    return [
        result(
            "sample_bind.rs",
            "LAYER_TABLE_use",
            layer_table_used(arm, table, slot_list, flag),
            f"table={table:#x} slot_list={slot_list:#x} flag={flag:#x}",
        ),
        result("sample_bind.rs", "SAMPLE_LOADER_use", loads_manager, f"{loader:#x}"),
        result("sample_bind.rs", "SAMPLE_TYPE_WORD_compare", compares, f"{type_word:#x}"),
        result(
            "sample_bind.rs",
            "SAMPLE_BIND_use",
            binder_matches(arm, binder, manager),
            f"{binder:#x}",
        ),
        result("live_return.rs", "LEVEL_RING_base_use", ring_base_used(arm, start), f"{start:#x}"),
        # Consistency of the two Rust values only; the voice count is EMPIRICAL.
        result(
            "live_return.rs",
            "LEVEL_RING_len_is_half_the_records",
            end - start == int(voices[1]) // 2,
            f"len={end - start} records={voices[1]}",
        ),
    ]


def default_dirs() -> tuple[Path, Path]:
    lle = os.environ.get("NS4_LLE_DIR")
    code = os.environ.get("NS4_ARM_CODE_166") or os.environ.get("NS4_ARM_CODE")
    return (
        Path(lle) if lle else DEFAULT_LLE_DIR,
        Path(code).parent if code else DEFAULT_FW_DIR,
    )


def missing_files(lle_dir: Path, fw_dir: Path) -> list[str]:
    return [f"lle:{n}" for n in LLE_FILES if not (lle_dir / n).is_file()] + [
        f"fw:{n}" for n in FW_FILES if not (fw_dir / n).is_file()
    ]


def run_all(src_dir: Path, lle_dir: Path, fw_dir: Path) -> list[dict[str, Any]]:
    return (
        check_route(src_dir, lle_dir, fw_dir)
        + check_fw_route(src_dir, lle_dir)
        + check_arm(src_dir, fw_dir)
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--src-dir", default=str(NORD_LLE_SRC), help="Path to crates/nord-lle/src")
    parser.add_argument("--lle-dir", default=None, help="Path to the LLE directory")
    parser.add_argument("--fw-dir", default=None, help="Path to unpacked firmware directory")
    args = parser.parse_args(argv)

    src_dir = Path(args.src_dir)
    for label, value in (("--src-dir", src_dir), ("--lle-dir", args.lle_dir)):
        if value is not None and not Path(value).is_dir():
            print(f"ERROR: {label} directory does not exist: {value}", file=sys.stderr)
            return 2
    if args.fw_dir is not None and not Path(args.fw_dir).is_dir():
        print(f"ERROR: --fw-dir directory does not exist: {args.fw_dir}", file=sys.stderr)
        return 2
    lle_default, fw_default = default_dirs()
    lle_dir = Path(args.lle_dir) if args.lle_dir else lle_default
    fw_dir = Path(args.fw_dir) if args.fw_dir else fw_default

    missing = missing_files(lle_dir, fw_dir)
    if missing:
        print(f"SKIP: reference data absent ({', '.join(missing)})")
        return 1 if os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1" else 0

    results = run_all(src_dir, lle_dir, fw_dir)
    failed = sum(not r["ok"] for r in results)
    for r in results:
        tag = "PASS" if r["ok"] else "FAIL"
        print(f"[{tag}] {r['file']} :: {r['check']}: {r['detail']}")
    print(f"\nSummary: {len(results) - failed}/{len(results)} passed, {failed} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
