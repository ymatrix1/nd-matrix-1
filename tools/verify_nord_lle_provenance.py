#!/usr/bin/env python3
"""Verify provenance-tagged constants in crates/nord-lle/src/ against local LLE and OS v1.66 dumps.

All constants and tables are parsed directly from the Rust source files under
`crates/nord-lle/src/` — no firmware literal is duplicated in this script, and no
firmware bytes or disassembly are written to the repository (D20, D128).

Usage:
    uv run python tools/verify_nord_lle_provenance.py
    uv run python tools/verify_nord_lle_provenance.py --lle-dir PATH --fw-dir PATH

When default reference paths are absent, the script exits 0 with a SKIP message.
When an explicit `--lle-dir` or `--fw-dir` flag points to a missing path, it exits non-zero.
"""

from __future__ import annotations

import argparse
import collections
import json
import re
import struct
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
NORD_LLE_SRC = ROOT / "crates" / "nord-lle" / "src"

DEFAULT_LLE_DIR = ROOT / ".reference" / "lle166"
DEFAULT_FW_DIR = ROOT / "target" / "fw_unpacked"
MAIN_REPO_LLE_DIR = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166")
MAIN_REPO_FW_DIR = Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked")

ARM_CODE_BASE = 0xC000_0000
STMFD_SP_MASK = 0xFFFF_0000
STMFD_SP_VAL = 0xE92D_0000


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


def is_arm_prologue(code: bytes, addr: int) -> bool:
    """Check whether the first 2 words at `addr` contain an `STMFD sp!, ...` prologue."""
    off = addr - ARM_CODE_BASE
    if off < 0 or off + 8 > len(code):
        return False
    w0, w1 = struct.unpack_from("<2I", code, off)
    return (w0 & STMFD_SP_MASK) == STMFD_SP_VAL or (w1 & STMFD_SP_MASK) == STMFD_SP_VAL


def check_route(src_dir: Path, lle_dir: Path) -> list[dict[str, Any]]:
    """Verify route.rs CHIP_NAMES, DM_WORDS, SYS_BASE, CORE2_BASE, L2_LOW against boot_log.jsonl."""
    src = (src_dir / "route.rs").read_text(encoding="utf-8")
    chip_names = parse_const_str_array(src, "CHIP_NAMES")
    dm_words = parse_const_int(src, "DM_WORDS")
    sys_base = parse_const_int(src, "SYS_BASE")
    core2_base = parse_const_int(src, "CORE2_BASE")
    l2_low = parse_const_int(src, "L2_LOW")

    boot_log = lle_dir / "boot_log.jsonl"
    srams: dict[tuple[str, int], bytes] = {}
    for chip in ("FX", "PNO", "ORG"):
        for c in (1, 2):
            p = lle_dir / chip / f"core{c}_sram.bin"
            if p.is_file():
                srams[(chip, c)] = p.read_bytes()

    total = 0
    bad_chip = 0
    bad_path = 0
    skipped = 0
    sy_count = 0
    max_dm: dict[tuple[int, str, int], int] = collections.defaultdict(int)
    matches: collections.Counter[tuple[int, str, int, str, int]] = collections.Counter()
    totals_nz: collections.Counter[tuple[int, str, int]] = collections.Counter()

    with boot_log.open("r", encoding="utf-8") as f:
        for line in f:
            r = json.loads(line)
            if r.get("phase") != "boot":
                continue
            total += 1
            comm = int(r["comm"])
            chip = str(r["chip"])
            path = int(r["path"])
            core = int(r["core"])
            w1 = int(r["w1"], 16)
            w2 = int(r["w2"], 16)

            if comm >= len(chip_names) or chip_names[comm] != chip:
                bad_chip += 1
            if (comm in (0, 1, 2) and path != 2) or (comm in (3, 4) and path != 1):
                bad_path += 1
            if chip == "SY":
                sy_count += 1
            if path == 2 and comm in (0, 1, 2):
                if l2_low <= w1 < sys_base:
                    continue
                dm = (w1 - (core2_base if w1 >= core2_base else sys_base)) // 4
                if dm >= dm_words:
                    skipped += 1
                else:
                    key = (comm, chip, core)
                    if dm > max_dm[key]:
                        max_dm[key] = dm
                    if w2 != 0:
                        totals_nz[key] += 1
                        off = dm * 4
                        for (sc, score), sb in srams.items():
                            if off + 4 <= len(sb) and struct.unpack_from("<I", sb, off)[0] == w2:
                                matches[(comm, chip, core, sc, score)] += 1

    # Confirm PNO1 matches exclusively PNO core 1 SRAM, FX1 peaks on FX1, FX2 peaks on FX2
    pno1_other = sum(
        v
        for (cm, ch, co, sc, score), v in matches.items()
        if (cm, ch, co) == (1, "PNO", 1) and (sc, score) != ("PNO", 1)
    )
    pno1_self = matches[(1, "PNO", 1, "PNO", 1)]
    fx1_self = matches[(0, "FX", 1, "FX", 1)]
    fx2_self = matches[(0, "FX", 2, "FX", 2)]
    max_dm_val = max(max_dm.values()) if max_dm else 0

    return [
        {
            "file": "crates/nord-lle/src/route.rs",
            "check": "CHIP_NAMES_and_paths",
            "ok": total > 0 and bad_chip == 0 and bad_path == 0,
            "detail": f"messages={total}, bad_chip={bad_chip}, bad_path={bad_path}",
        },
        {
            "file": "crates/nord-lle/src/route.rs",
            "check": "DM_WORDS_bounds",
            "ok": total > 0 and skipped == 0 and max_dm_val < dm_words,
            "detail": f"skipped={skipped}, max_dm={max_dm_val:#x} < DM_WORDS={dm_words:#x}",
        },
        {
            "file": "crates/nord-lle/src/route.rs",
            "check": "sram_initial_dm_matches",
            "ok": pno1_self > 0 and pno1_other == 0 and fx1_self > 0 and fx2_self > 0,
            "detail": f"PNO1={pno1_self} (other={pno1_other}), FX1={fx1_self}, FX2={fx2_self}",
        },
        {
            "file": "crates/nord-lle/src/load/boot_log.rs",
            "check": "boot_log_sy_count",
            "ok": sy_count == 290,
            "detail": f"total_boot_messages={total}, sy_messages={sy_count}",
        },
    ]


def check_fw_route_desc(src_dir: Path, lle_dir: Path) -> list[dict[str, Any]]:
    """Verify fw_route/desc.rs TABLE bounds against FX, PNO, ORG core1_l2.bin."""
    src = (src_dir / "fw_route" / "desc.rs").read_text(encoding="utf-8")
    l2_base = parse_const_int(src, "L2_BASE")
    table_start, table_end = parse_const_range(src, "TABLE")
    core1 = parse_const_int(src, "CORE1")
    core_span = parse_const_int(src, "CORE_SPAN")
    wnr = parse_const_int(src, "WNR")
    twod = parse_const_int(src, "TWOD")

    results: list[dict[str, Any]] = []
    for chip in ("FX", "PNO", "ORG"):
        l2 = (lle_dir / chip / "core1_l2.bin").read_bytes()
        in_table = parse_descs(l2, l2_base, table_start, table_end, core1, core_span, wnr, twod)
        all_descs = parse_descs(
            l2, l2_base, l2_base, l2_base + len(l2), core1, core_span, wnr, twod
        )
        outside = [d for d in all_descs if not (table_start <= d["at"] < table_end)]
        lo = min(d["at"] for d in in_table) if in_table else 0
        hi = max(d["at"] for d in in_table) if in_table else 0
        results.append(
            {
                "file": "crates/nord-lle/src/fw_route/desc.rs",
                "check": f"TABLE_bounds_{chip}",
                "ok": len(in_table) > 0 and len(outside) == 0,
                "detail": f"in_table={len(in_table)} ({lo:#x}..{hi:#x}), outside={len(outside)}",
            }
        )
    return results


def check_fw_route_sy(src_dir: Path, lle_dir: Path) -> list[dict[str, Any]]:
    """Verify fw_route/sy.rs CONSUMERS each have one closed RING_WORDS 1D receive ring."""
    desc_src = (src_dir / "fw_route" / "desc.rs").read_text(encoding="utf-8")
    l2_base = parse_const_int(desc_src, "L2_BASE")
    table_start, table_end = parse_const_range(desc_src, "TABLE")
    core1 = parse_const_int(desc_src, "CORE1")
    core_span = parse_const_int(desc_src, "CORE_SPAN")
    wnr = parse_const_int(desc_src, "WNR")
    twod = parse_const_int(desc_src, "TWOD")

    sy_src = (src_dir / "fw_route" / "sy.rs").read_text(encoding="utf-8")
    slice_words = parse_const_int(sy_src, "SLICE")
    ring_words = 2 * slice_words
    consumers = parse_consumers(sy_src, "CONSUMERS")

    descs_by_dir: dict[str, list[dict[str, Any]]] = {}
    for _, d, _ in consumers:
        if d not in descs_by_dir:
            l2 = (lle_dir / d / "core1_l2.bin").read_bytes()
            descs_by_dir[d] = parse_descs(
                l2, l2_base, table_start, table_end, core1, core_span, wnr, twod
            )

    results: list[dict[str, Any]] = []
    for dest, d, core in consumers:
        cands = [
            x
            for x in descs_by_dir[d]
            if not x["is_2d"]
            and x["is_rx"]
            and x["xcnt"] == ring_words
            and x["core_dm"] is not None
            and x["core_dm"][0] == core
        ]
        by_at = {x["at"]: x for x in cands}
        pairs = []
        seen: set[int] = set()
        for x in cands:
            if x["at"] in seen:
                continue
            nxt = by_at.get(x["next"])
            if nxt is not None and nxt["next"] == x["at"]:
                seen.add(x["at"])
                seen.add(nxt["at"])
                pairs.append((x["at"], nxt["at"]))
        results.append(
            {
                "file": "crates/nord-lle/src/fw_route/sy.rs",
                "check": f"CONSUMERS_rx_ring_{dest}",
                "ok": len(pairs) == 1,
                "detail": f"dir={d} core={core + 1} ring_words={ring_words} pairs={len(pairs)}",
            }
        )
    return results


def check_arm_literals(src_dir: Path, fw_dir: Path) -> list[dict[str, Any]]:
    """Verify ARM addresses and literals directly parsed from nord-lle against bank0_CODE.bin."""
    code = (fw_dir / "bank0_CODE.bin").read_bytes()
    results: list[dict[str, Any]] = []

    def lit_count(val: int) -> int:
        return code.count(struct.pack("<I", val))

    # sample_bind.rs
    sb_src = (src_dir / "sample_bind.rs").read_text(encoding="utf-8")
    for const in ("LAYER_TABLE", "SAMPLE_MANAGER", "SAMPLE_TYPE_WORD"):
        val = parse_const_int(sb_src, const)
        hits = lit_count(val)
        results.append(
            {
                "file": "crates/nord-lle/src/sample_bind.rs",
                "check": f"{const}_literal",
                "ok": hits > 0,
                "detail": f"{val:#010x} hits={hits} in bank0_CODE.bin",
            }
        )
    for const in ("SAMPLE_LOADER", "SAMPLE_BIND"):
        val = parse_const_int(sb_src, const)
        ok = is_arm_prologue(code, val)
        results.append(
            {
                "file": "crates/nord-lle/src/sample_bind.rs",
                "check": f"{const}_prologue",
                "ok": ok,
                "detail": f"{val:#010x} arm_prologue={ok}",
            }
        )

    # sound_bind.rs
    sound_src = (src_dir / "sound_bind.rs").read_text(encoding="utf-8")
    stride = parse_const_int(sound_src, "PIANO_CORE_STRIDE")
    hits = lit_count(stride)
    results.append(
        {
            "file": "crates/nord-lle/src/sound_bind.rs",
            "check": "PIANO_CORE_STRIDE_literal",
            "ok": hits > 0,
            "detail": f"{stride:#x} hits={hits} in bank0_CODE.bin",
        }
    )

    # fx_install_at.rs
    fx_src = (src_dir / "fx_install_at.rs").read_text(encoding="utf-8")
    vtable = parse_const_int(fx_src, "PUMP_VTABLE")
    v_hits = lit_count(vtable)
    v_off = vtable - ARM_CODE_BASE
    v_ptrs_ok = False
    if 0 <= v_off and v_off + 16 <= len(code):
        ptrs = struct.unpack_from("<4I", code, v_off)
        v_ptrs_ok = all(ARM_CODE_BASE <= p < ARM_CODE_BASE + len(code) for p in ptrs)
    results.append(
        {
            "file": "crates/nord-lle/src/fx_install_at.rs",
            "check": "PUMP_VTABLE_literal_and_ptrs",
            "ok": v_hits > 0 and v_ptrs_ok,
            "detail": f"{vtable:#010x} hits={v_hits} first4_in_code={v_ptrs_ok}",
        }
    )
    pump_fn = parse_const_int(fx_src, "PUMP_FN")
    results.append(
        {
            "file": "crates/nord-lle/src/fx_install_at.rs",
            "check": "PUMP_FN_prologue",
            "ok": is_arm_prologue(code, pump_fn),
            "detail": f"{pump_fn:#010x} arm_prologue={is_arm_prologue(code, pump_fn)}",
        }
    )

    # live_return.rs
    lr_src = (src_dir / "live_return.rs").read_text(encoding="utf-8")
    lr_start, lr_end = parse_const_range(lr_src, "LEVEL_RING")
    lr_hits = lit_count(lr_start)
    results.append(
        {
            "file": "crates/nord-lle/src/live_return.rs",
            "check": "LEVEL_RING_start_literal",
            "ok": lr_hits > 0 and (lr_end - lr_start) == 57,
            "detail": f"{lr_start:#x}..{lr_end:#x} (len={lr_end - lr_start}) hits={lr_hits}",
        }
    )

    # tick_budget.rs (informational only: confirms literal exists, does NOT promote CPU_HZ)
    tb_src = (src_dir / "tick_budget.rs").read_text(encoding="utf-8")
    cpu_hz = parse_const_int(tb_src, "CPU_HZ")
    half_hz = cpu_hz // 2
    results.append(
        {
            "file": "crates/nord-lle/src/tick_budget.rs",
            "check": "CPU_HZ_literal_present_stays_assumed",
            "ok": lit_count(cpu_hz) > 0 and lit_count(half_hz) > 0,
            "detail": (
                f"CPU_HZ={cpu_hz} hits={lit_count(cpu_hz)}, "
                f"half={half_hz} hits={lit_count(half_hz)} (stays ASSUMED: no PLL0 write)"
            ),
        }
    )

    return results


def resolve_dir(explicit: str | None, candidates: list[Path], label: str) -> Path | None:
    """Resolve a reference directory. Explicit missing path raises SystemExit(2)."""
    if explicit is not None:
        p = Path(explicit)
        if not p.is_dir():
            print(f"ERROR: explicit {label} directory does not exist: {p}", file=sys.stderr)
            raise SystemExit(2)
        return p
    for c in candidates:
        if c.is_dir():
            return c
    return None


def run_all(src_dir: Path, lle_dir: Path, fw_dir: Path) -> list[dict[str, Any]]:
    results: list[dict[str, Any]] = []
    results.extend(check_route(src_dir, lle_dir))
    results.extend(check_fw_route_desc(src_dir, lle_dir))
    results.extend(check_fw_route_sy(src_dir, lle_dir))
    results.extend(check_arm_literals(src_dir, fw_dir))
    return results


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--src-dir", default=str(NORD_LLE_SRC), help="Path to crates/nord-lle/src")
    parser.add_argument("--lle-dir", default=None, help="Path to lle166 reference directory")
    parser.add_argument("--fw-dir", default=None, help="Path to unpacked bank0 firmware directory")
    args = parser.parse_args(argv)

    src_dir = Path(args.src_dir)
    if not src_dir.is_dir():
        print(f"ERROR: source directory does not exist: {src_dir}", file=sys.stderr)
        return 2

    lle_dir = resolve_dir(args.lle_dir, [DEFAULT_LLE_DIR, MAIN_REPO_LLE_DIR], "--lle-dir")
    fw_dir = resolve_dir(args.fw_dir, [DEFAULT_FW_DIR, MAIN_REPO_FW_DIR], "--fw-dir")

    if lle_dir is None or fw_dir is None:
        missing = []
        if lle_dir is None:
            missing.append("lle166")
        if fw_dir is None:
            missing.append("fw_unpacked")
        print(f"SKIP: default reference data absent ({', '.join(missing)})")
        return 0

    results = run_all(src_dir, lle_dir, fw_dir)
    passed = sum(1 for r in results if r["ok"])
    failed = len(results) - passed
    for r in results:
        tag = "PASS" if r["ok"] else "FAIL"
        print(f"[{tag}] {r['file']} :: {r['check']} — {r['detail']}")
    print(f"\nSummary: {passed}/{len(results)} passed, {failed} failed")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
