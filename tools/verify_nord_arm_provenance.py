#!/usr/bin/env python3
"""Verify promotable provenance constants in crates/nord-arm/src/ against firmware artifacts.

Parses constants directly from the Rust source files (no duplicated literals):
- crates/nord-arm/src/machine/layout/known.rs    (V166/V168 image_len, hash, init_array, 30 addrs)
- crates/nord-arm/src/machine/layout/discover.rs (INIT_ENTRY)
- crates/nord-arm/src/machine/flash_dev.rs       (AUTOSELECT, doc-listed accepted IDs, BANK1, BANK2)
- crates/nord-arm/src/machine/dsp_return.rs      (SY_CHIP)
- crates/nord-arm/src/machine/uart.rs            (UART2_BASE, UART2_IRQ, LSR, RBR)
- crates/nord-arm/src/machine/library.rs         (PIANO_TYPE_WORD)

Checks them against:
- v1.66 bank0_CODE.bin (size, FNV-1a 64, init_array, INIT_ENTRY uniqueness, cell refs,
  AUTOSELECT CMP immediates, UART2_BASE literal pool + mov #UART2_IRQ, PIANO_TYPE_WORD)
- v1.66 bank0_SRAM.bin (UART2 ISR LDR offsets for LSR and RBR)
- .reference/lle166/boot_log.jsonl (SY_CHIP comm index, BANK1/BANK2 flash boot writes)
- docs/research/data/arm-addr-v166-v168.csv (V166 -> V168 address map, always present in repo)

Clean SKIP if default firmware paths are absent; exit != 0 if an explicit flag points to a
missing file. Never prints firmware bytes or disassembly (D20/D128).
"""

from __future__ import annotations

import argparse
import csv
import json
import re
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOAD_BASE = 0xC000_0000
AUTOSELECT_PROBE_RANGE = (0xC002_3814, 0xC002_3A44)
UART2_ISR_OFFSET = 0x434

DEFAULT_CODE_CANDIDATES = [
    ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin",
    Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin"),
]
DEFAULT_SRAM_CANDIDATES = [
    ROOT / "target" / "fw_unpacked" / "bank0_SRAM.bin",
    Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_SRAM.bin"),
]
DEFAULT_BOOT_LOG_CANDIDATES = [
    ROOT / ".reference" / "lle166" / "boot_log.jsonl",
    Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166\boot_log.jsonl"),
]
DEFAULT_ADDR_CSV = ROOT / "docs" / "research" / "data" / "arm-addr-v166-v168.csv"


def _parse_int(token: str) -> int:
    return int(token.replace("_", ""), 0)


def _find_const_int(src: str, name: str) -> int:
    m = re.search(
        rf"(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*u(?:32|64|size)\s*=\s*(0x[0-9A-Fa-f_]+|\d[\d_]*)\s*;",
        src,
    )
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


def parse_autoselect(src: str) -> tuple[list[tuple[int, int]], set[int]]:
    m = re.search(
        r"pub\s+const\s+AUTOSELECT\s*:\s*\[\(u32,\s*u32\);\s*\d+\]\s*=\s*\[([^\]]+)\]", src
    )
    if not m:
        raise ValueError("const AUTOSELECT not found")
    pairs = [
        (_parse_int(a), _parse_int(b))
        for a, b in re.findall(
            r"\(\s*(0x[0-9A-Fa-f_]+|\d+)\s*,\s*(0x[0-9A-Fa-f_]+|\d+)\s*\)", m.group(1)
        )
    ]
    # Also parse the accepted manufacturer / device / family IDs documented above AUTOSELECT.
    norm = re.sub(r"\r?\n///\s*", " ", src)
    accepted: set[int] = set()
    for pat in (
        r"manufacturer\s+((?:`?0x[0-9A-Fa-f]+`?(?:,\s*|\s+or\s+))+`?0x[0-9A-Fa-f]+`?)",
        r"device byte\s+((?:`?0x[0-9A-Fa-f]+`?(?:,\s*|\s+or\s+))+`?0x[0-9A-Fa-f]+`?)",
        r"family byte at `0xE` of\s+((?:`?0x[0-9A-Fa-f]+`?(?:,\s*|\s+or\s+))+`?0x[0-9A-Fa-f]+`?)",
    ):
        dm = re.search(pat, norm, re.IGNORECASE)
        if dm:
            accepted.update(int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]+", dm.group(1)))
    return pairs, accepted


def parse_repo_constants(root: Path = ROOT) -> dict[str, object]:
    known_src = (root / "crates/nord-arm/src/machine/layout/known.rs").read_text(encoding="utf-8")
    discover_src = (root / "crates/nord-arm/src/machine/layout/discover.rs").read_text(
        encoding="utf-8"
    )
    flash_src = (root / "crates/nord-arm/src/machine/flash_dev.rs").read_text(encoding="utf-8")
    dsp_src = (root / "crates/nord-arm/src/machine/dsp_return.rs").read_text(encoding="utf-8")
    uart_src = (root / "crates/nord-arm/src/machine/uart.rs").read_text(encoding="utf-8")
    lib_src = (root / "crates/nord-arm/src/machine/library.rs").read_text(encoding="utf-8")

    autoselect, accepted_ids = parse_autoselect(flash_src)
    return {
        "v166": parse_layout_block(known_src, "V166"),
        "v168": parse_layout_block(known_src, "V168"),
        "init_entry": _find_const_int(discover_src, "INIT_ENTRY"),
        "bank1": _find_const_int(flash_src, "BANK1"),
        "bank2": _find_const_int(flash_src, "BANK2"),
        "autoselect": autoselect,
        "autoselect_accepted": accepted_ids,
        "sy_chip": _find_const_int(dsp_src, "SY_CHIP"),
        "uart2_base": _find_const_int(uart_src, "UART2_BASE"),
        "uart2_irq": _find_const_int(uart_src, "UART2_IRQ"),
        "uart2_lsr": _find_const_int(uart_src, "LSR"),
        "uart2_rbr": _find_const_int(uart_src, "RBR"),
        "piano_type_word": _find_const_int(lib_src, "PIANO_TYPE_WORD"),
    }


def fnv1a64(data: bytes) -> int:
    h = 0xCBF2_9CE4_8422_2325
    for b in data:
        h ^= b
        h = (h * 0x100_0000_01B3) & 0xFFFF_FFFF_FFFF_FFFF
    return h


def find_u32_aligned(buf: bytes, value: int) -> list[int]:
    pat = struct.pack("<I", value & 0xFFFF_FFFF)
    out: list[int] = []
    pos = 0
    while True:
        idx = buf.find(pat, pos)
        if idx == -1:
            break
        if idx % 4 == 0:
            out.append(idx)
        pos = idx + 4
    return out


def arm_cmp_immediates(buf: bytes, start_addr: int, end_addr: int) -> set[int]:
    lo = start_addr - LOAD_BASE
    hi = end_addr - LOAD_BASE
    if lo < 0 or hi > len(buf) or lo >= hi:
        return set()
    imms: set[int] = set()
    for off in range(lo, hi, 4):
        w = struct.unpack_from("<I", buf, off)[0]
        if (w & 0x0FE0_0000) == 0x0340_0000:
            imm = w & 0xFF
            rot = ((w >> 8) & 0xF) * 2
            val = ((imm >> rot) | (imm << (32 - rot))) & 0xFFFF_FFFF if rot else imm
            imms.add(val)
    return imms


def check_addr_csv(consts: dict[str, object], csv_path: Path) -> list[tuple[str, bool, str]]:
    v166_addrs: dict[str, int] = consts["v166"]["addrs"]  # type: ignore[index]
    v168_addrs: dict[str, int] = consts["v168"]["addrs"]  # type: ignore[index]
    addr_map: dict[int, int] = {}
    with csv_path.open(encoding="utf-8") as f:
        for row in csv.DictReader(f):
            if row.get("v166") and row.get("v168"):
                addr_map[int(row["v166"], 16)] = int(row["v168"], 16)

    matched = 0
    mismatches: list[str] = []
    missing: list[str] = []
    for name, a166 in v166_addrs.items():
        if a166 not in addr_map:
            missing.append(name)
        elif addr_map[a166] != v168_addrs.get(name):
            mismatches.append(
                f"{name}:csv=0x{addr_map[a166]:08X},rs=0x{v168_addrs.get(name, 0):08X}"
            )
        else:
            matched += 1
    ok = not mismatches and not missing and matched == len(v166_addrs)
    detail = (
        f"matched={matched}/{len(v166_addrs)}, mismatched={len(mismatches)}, missing={len(missing)}"
    )
    if mismatches:
        detail += f" ({', '.join(mismatches[:3])})"
    if missing:
        detail += f" (missing: {', '.join(missing[:3])})"
    return [("layout_v166_v168_csv", ok, detail)]


def check_code_bin(consts: dict[str, object], code: bytes) -> list[tuple[str, bool, str]]:
    results: list[tuple[str, bool, str]] = []
    v166: dict[str, object] = consts["v166"]  # type: ignore[assignment]
    v166_addrs: dict[str, int] = v166["addrs"]  # type: ignore[assignment]

    exp_len = int(v166["image_len"])  # type: ignore[arg-type]
    results.append(
        ("v166_image_len", len(code) == exp_len, f"actual={len(code)}, expected={exp_len}")
    )

    exp_hash = int(v166["image_hash"])  # type: ignore[arg-type]
    act_hash = fnv1a64(code)
    results.append(
        (
            "v166_image_hash",
            act_hash == exp_hash,
            f"actual=0x{act_hash:016x}, expected=0x{exp_hash:016x}",
        )
    )

    init_entry = int(consts["init_entry"])  # type: ignore[arg-type]
    entry_hits = find_u32_aligned(code, init_entry)
    results.append(
        (
            "discover_init_entry_unique",
            len(entry_hits) == 1,
            f"hits={len(entry_hits)}"
            + (f" @0x{LOAD_BASE + entry_hits[0]:08X}" if entry_hits else ""),
        )
    )

    init_array: list[int] = v166["init_array"]  # type: ignore[assignment]
    seq = struct.pack(f"<{len(init_array)}I", *init_array)
    seq_hits = []
    pos = 0
    while True:
        idx = code.find(seq, pos)
        if idx == -1:
            break
        if idx % 4 == 0:
            seq_hits.append(idx)
        pos = idx + 4
    results.append(
        (
            "v166_init_array_unique",
            len(seq_hits) == 1 and init_array[0] == init_entry,
            f"hits={len(seq_hits)}, head_matches_init_entry={init_array[0] == init_entry}",
        )
    )

    for cell in ("port_object_ptr", "comm_table", "irq_table"):
        hits = find_u32_aligned(code, v166_addrs[cell])
        results.append((f"v166_cell_{cell}", len(hits) > 0, f"literal_hits={len(hits)}"))

    imms = arm_cmp_immediates(code, *AUTOSELECT_PROBE_RANGE)
    accepted: set[int] = consts["autoselect_accepted"]  # type: ignore[assignment]
    autoselect_pairs: list[tuple[int, int]] = consts["autoselect"]  # type: ignore[assignment]
    autoselect_vals = {v for k, v in autoselect_pairs if k in (0, 1, 0xE)}
    missing_acc = sorted(accepted - imms)
    missing_auto = sorted(autoselect_vals - imms)
    results.append(
        (
            "flash_autoselect_probe_ids",
            bool(accepted) and not missing_acc and not missing_auto,
            f"accepted={len(accepted)}, missing_accepted={[hex(x) for x in missing_acc]}, "
            f"missing_default={[hex(x) for x in missing_auto]}",
        )
    )

    uart_base = int(consts["uart2_base"])  # type: ignore[arg-type]
    uart_irq = int(consts["uart2_irq"])  # type: ignore[arg-type]
    uart_hits = find_u32_aligned(code, uart_base)
    irq_near = 0
    for off in uart_hits:
        lo = max(0, off - 0x200)
        for i in range(lo, off, 4):
            w = struct.unpack_from("<I", code, i)[0]
            if (w & 0x0FFF_0000) == 0x03A0_0000 and (w & 0xFFF) == uart_irq:
                irq_near += 1
                break
    results.append(
        (
            "uart2_base_and_irq",
            len(uart_hits) > 0 and irq_near == len(uart_hits),
            f"base_hits={len(uart_hits)}, irq_mov_matches={irq_near}",
        )
    )

    piano_word = int(consts["piano_type_word"])  # type: ignore[arg-type]
    piano_hits = find_u32_aligned(code, piano_word)
    results.append(("library_piano_type_word", len(piano_hits) >= 1, f"hits={len(piano_hits)}"))
    return results


def check_sram_bin(consts: dict[str, object], sram: bytes) -> list[tuple[str, bool, str]]:
    lsr_off = int(consts["uart2_lsr"])  # type: ignore[arg-type]
    rbr_off = int(consts["uart2_rbr"])  # type: ignore[arg-type]
    found_lsr = False
    found_rbr = False
    base_reg: int | None = None
    limit = min(len(sram) - 4, UART2_ISR_OFFSET + 30 * 4)
    for off in range(UART2_ISR_OFFSET, limit, 4):
        w = struct.unpack_from("<I", sram, off)[0]
        if (w & 0x0E00_0000) == 0x0400_0000 and (w & (1 << 20)):
            rn = (w >> 16) & 0xF
            rd = (w >> 12) & 0xF
            imm = w & 0xFFF
            if base_reg is None and imm == lsr_off and rn == 8:
                continue
            if imm == lsr_off and base_reg is None:
                base_reg = rn
                found_lsr = True
            elif base_reg is not None and rn == base_reg and imm == rbr_off:
                found_rbr = True
            elif base_reg is not None and imm == lsr_off and rn == base_reg:
                found_lsr = True
            # Handle the `ldr r5, [r3, #0]; ldr r3, [r5, #0x14]; ldr r9, [r5, #0]` pattern
            if not found_lsr and imm == 0 and rn == 3 and base_reg is None:
                base_reg = rd
        if w == 0xE8BD_87F0:
            break
    return [
        (
            "uart2_isr_lsr_rbr",
            found_lsr and found_rbr,
            f"lsr_0x{lsr_off:x}={found_lsr}, rbr_0x{rbr_off:x}={found_rbr}",
        )
    ]


def check_boot_log(consts: dict[str, object], log_path: Path) -> list[tuple[str, bool, str]]:
    sy_chip = int(consts["sy_chip"])  # type: ignore[arg-type]
    bank1 = int(consts["bank1"])  # type: ignore[arg-type]
    bank2 = int(consts["bank2"])  # type: ignore[arg-type]

    sy_total = 0
    sy_match = 0
    b1_hits = 0
    b2_hits = 0
    cmds: set[int] = set()
    with log_path.open(encoding="utf-8") as f:
        for line in f:
            if not line.strip():
                continue
            rec = json.loads(line)
            chip = rec.get("chip")
            comm = rec.get("comm")
            w1 = int(rec["w1"], 16)
            w2 = int(rec["w2"], 16)
            if chip == "SY":
                sy_total += 1
                if comm == sy_chip:
                    sy_match += 1
            if chip in ("SY", "SMP"):
                if (w1 & 0xFF00_0000) == bank1:
                    b1_hits += 1
                    cmds.add(w2)
                elif (w1 & 0xFF00_0000) == bank2:
                    b2_hits += 1
    results = [
        (
            "dsp_return_sy_chip",
            sy_total > 0 and sy_match == sy_total,
            f"sy_comm_{sy_chip}={sy_match}/{sy_total}",
        ),
        (
            "flash_dev_bank_writes",
            b1_hits > 0 and b2_hits > 0 and 0xFF not in cmds and 0xA0 not in cmds,
            f"bank1_writes={b1_hits}, bank2_writes={b2_hits}, cmds={sorted(hex(c) for c in cmds)}",
        ),
    ]
    return results


def _resolve_optional(
    explicit: str | None, candidates: list[Path], label: str
) -> tuple[Path | None, bool]:
    if explicit is not None:
        p = Path(explicit)
        if not p.is_file():
            print(f"ERROR: explicit --{label} file not found: {p}", file=sys.stderr)
            return None, True
        return p, False
    for c in candidates:
        if c.is_file():
            return c, False
    return None, False


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--code", help="Path to v1.66 bank0_CODE.bin")
    ap.add_argument("--sram", help="Path to v1.66 bank0_SRAM.bin")
    ap.add_argument("--boot-log", help="Path to lle166 boot_log.jsonl")
    ap.add_argument("--addr-csv", help="Path to arm-addr-v166-v168.csv")
    args = ap.parse_args(argv)

    consts = parse_repo_constants(ROOT)
    results: list[tuple[str, bool, str]] = []
    skipped: list[str] = []

    addr_csv, err = _resolve_optional(args.addr_csv, [DEFAULT_ADDR_CSV], "addr-csv")
    if err:
        return 2
    if addr_csv:
        results.extend(check_addr_csv(consts, addr_csv))
    else:
        skipped.append("addr-csv")

    code_path, err = _resolve_optional(args.code, DEFAULT_CODE_CANDIDATES, "code")
    if err:
        return 2
    if code_path:
        results.extend(check_code_bin(consts, code_path.read_bytes()))
    else:
        skipped.append("bank0_CODE.bin")

    sram_path, err = _resolve_optional(args.sram, DEFAULT_SRAM_CANDIDATES, "sram")
    if err:
        return 2
    if sram_path:
        results.extend(check_sram_bin(consts, sram_path.read_bytes()))
    else:
        skipped.append("bank0_SRAM.bin")

    log_path, err = _resolve_optional(args.boot_log, DEFAULT_BOOT_LOG_CANDIDATES, "boot-log")
    if err:
        return 2
    if log_path:
        results.extend(check_boot_log(consts, log_path))
    else:
        skipped.append("boot_log.jsonl")

    passed = sum(1 for _, ok, _ in results if ok)
    failed = sum(1 for _, ok, _ in results if not ok)
    for name, ok, detail in results:
        tag = "PASS" if ok else "FAIL"
        print(f"{tag:4s}  {name}: {detail}")
    if skipped:
        print(f"SKIP: absent default inputs: {', '.join(skipped)}")
    print(f"SUMMARY: passed={passed}, failed={failed}, skipped={len(skipped)}")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
