#!/usr/bin/env python3
"""Compare `crates/nord-sharc` constants with CCES and Windows SDK headers.

    python tools/verify_sharc_w21_provenance.py [--cces DIR] [--winsdk DIR] [--root DIR]

Reads constants, ranges, `Channel::read` offsets and register name tables from the Rust sources and
checks them against the CCES 2.12.1 ArchDef XMLs and `sys/ADSP_21571*.h` headers, and the Windows
SDK `um/WinBase.h` and `um/winnt.h`.

No source comment cites this tool: it has not been run against installed headers. It is for a
machine that has them.

CCES: `--cces`, else `NS4_CCES`, else `.reference/cces`. Windows SDK include directory of one
version: `--winsdk`, else `NS4_WINSDK`, else `.reference/winsdk`, else the newest under
`%ProgramFiles(x86)%/Windows Kits/10/Include`.

An absent default source prints `SKIPPED` (exit 0, or 1 under `NS4_REQUIRE_IMAGES=1`). Exits 2
when a path given by option or variable lacks files, 1 on any mismatch.
"""

from __future__ import annotations

import argparse
import os
import re
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CCES = REPO_ROOT / ".reference" / "cces"
DEFAULT_WINSDK = REPO_ROOT / ".reference" / "winsdk"
# Where the L1 views of `ADSP-21489-memory.xml` are looked for (first and last address).
NW_WINDOW = (0x80000, 0xFFFFF)
SW_WINDOW = (0x100000, 0x1FFFFF)
MIN_UNIV_CODES = 20

ARCHDEF_FILES = (
    "System/ArchDef/ADSP-21489-memory.xml",
    "System/ArchDef/ADSP-21571-memory.xml",
    "System/ArchDef/ADSP-214xx-core.xml",
    "System/ArchDef/ADSP-215xx-core.xml",
)
DMA_DEVICE_H = "SHARC/include/sys/ADSP_21571_device.h"
DMA_DEF_H = "SHARC/include/sys/ADSP_21571.h"

# Maps `Channel` Rust field name -> `ADI_DMA_TypeDef` C field name.
DMA_FIELD_MAP = {
    "nxt": "DSCPTR_NXT",
    "addrstart": "ADDRSTART",
    "cfg": "CFG",
    "xcnt": "XCNT",
    "xmod": "XMOD",
    "ycnt": "YCNT",
    "ymod": "YMOD",
    "dscptr_cur": "DSCPTR_CUR",
    "dscptr_prv": "DSCPTR_PRV",
    "addr_cur": "ADDR_CUR",
    "stat": "STAT",
    "xcnt_cur": "XCNT_CUR",
    "ycnt_cur": "YCNT_CUR",
}

DMA_BIT_CONSTS = (
    ("EN", "BITP_DMA_CFG_EN"),
    ("WNR", "BITP_DMA_CFG_WNR"),
    ("TWAIT", "BITP_DMA_CFG_TWAIT"),
    ("TWOD", "BITP_DMA_CFG_TWOD"),
    ("IRQDONE", "BITP_DMA_STAT_IRQDONE"),
)

WIN_CONSTS = (
    "NORMAL_PRIORITY_CLASS",
    "HIGH_PRIORITY_CLASS",
    "THREAD_PRIORITY_NORMAL",
    "THREAD_PRIORITY_HIGHEST",
    "THREAD_PRIORITY_TIME_CRITICAL",
)


def parse_rust_int(text: str, name: str) -> int:
    """Parse `const NAME: ty = <int or 1 << N>;` from Rust source."""
    m = re.search(rf"\bconst\s+{re.escape(name)}\s*:\s*[\w<>]+\s*=\s*([^;]+);", text)
    if not m:
        raise ValueError(f"Rust constant not found: {name}")
    expr = m.group(1).strip()
    shift = re.fullmatch(r"1\s*<<\s*(\d+)", expr)
    if shift:
        return 1 << int(shift.group(1))
    return int(expr.replace("_", ""), 0)


def parse_rust_range(text: str, name: str) -> tuple[int, int]:
    """Parse `const NAME: std::ops::Range<u32> = LO..HI;` from Rust source."""
    m = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*[^=]+=\s*([0-9a-fA-FxX_]+)\s*\.\.\s*([0-9a-fA-FxX_]+)\s*;",
        text,
    )
    if not m:
        raise ValueError(f"Rust range not found: {name}")
    return int(m.group(1).replace("_", ""), 0), int(m.group(2).replace("_", ""), 0)


def parse_dma_read_offsets(dma_rs: str) -> dict[str, int]:
    """Parse `0xXX => self.<field>` arms from `Channel::read` in `dma.rs`."""
    m = re.search(
        r"pub fn read\(&self, off: u32\) -> u32\s*\{\s*match off\s*\{(.*?)\n\s*\}", dma_rs, re.S
    )
    if not m:
        raise ValueError("Channel::read match block not found in dma.rs")
    offsets: dict[str, int] = {}
    for line in m.group(1).splitlines():
        arm = re.search(r"(0x[0-9A-Fa-f_]+)\s*=>\s*self\.([a-z_]+)\b", line)
        if arm:
            offsets[arm.group(2)] = int(arm.group(1).replace("_", ""), 16)
    return offsets


def parse_adi_dma_offsets(device_h: str) -> dict[str, int]:
    """Compute byte offsets of fields in `ADI_DMA_TypeDef` (32-bit SHARC ABI)."""
    m = re.search(
        r"typedef struct[^;{]*ADI_DMA[^;{]*\{([^}]*)\}\s*ADI_DMA_TypeDef\s*;",
        device_h,
        re.S,
    )
    if not m:
        raise ValueError("ADI_DMA_TypeDef struct not found in ADSP_21571_device.h")
    offsets: dict[str, int] = {}
    cur = 0
    for raw in m.group(1).splitlines():
        line = re.sub(r"/\*.*?\*/", "", raw).strip()
        if not line or not line.endswith(";"):
            continue
        arr = re.search(r"\buint8_t\s+RESERVED\d*\[(\d+)\]\s*;", line)
        if arr:
            cur += int(arr.group(1))
            continue
        fld = re.search(r"\b([A-Z][A-Z0-9_]*)\s*;", line)
        if fld:
            offsets[fld.group(1)] = cur
            cur += 4
    return offsets


def parse_c_bitpos(header: str, macro: str) -> int:
    m = re.search(rf"#define\s+{re.escape(macro)}\s+(\d+)\b", header)
    if not m:
        raise ValueError(f"Macro not found: {macro}")
    return int(m.group(1))


def parse_xml_field_bit(xml_text: str, parent: str, field: str) -> tuple[int, int]:
    """Return `(bit-position, bit-size)` for `<register name=... parent=parent>`."""
    for m in re.finditer(r"<register\b[^>]*>", xml_text):
        tag = m.group(0)
        pm = re.search(r'parent="([^"]+)"', tag)
        nm = re.search(r'name="([^"]+)"', tag)
        if not pm or not nm or pm.group(1) != parent:
            continue
        short = nm.group(1).split(".")[-1]
        if short == field:
            bp = re.search(r'bit-position="(\d+)"', tag)
            bs = re.search(r'bit-size="(\d+)"', tag)
            if bp and bs:
                return int(bp.group(1)), int(bs.group(1))
    raise ValueError(f"XML field not found: {parent}.{field}")


def parse_univ_regs_60_7f(core_xml: str) -> dict[int, str]:
    out: dict[int, str] = {}
    for m in re.finditer(
        r'<register name="(\w+)"[^>]*?type="REG_TYPE_UNIV"[^>]*?index="(0x[0-9A-Fa-f]+)"',
        core_xml,
    ):
        code = int(m.group(2), 16)
        if 0x60 <= code <= 0x7F:
            out[code] = m.group(1).upper()
    return out


def parse_rust_name_arrays(regs_rs: str) -> tuple[list[str], list[str]]:
    out = []
    for name in ("SYS6", "SYS7"):
        m = re.search(rf"const {name}: \[&str; \d+\] = \[(.*?)\];", regs_rs, re.S)
        if not m:
            raise ValueError(f"Array not found in visa/regs.rs: {name}")
        out.append([s.upper() for s in re.findall(r'"([^"]*)"', m.group(1))])
    return out[0], out[1]


def parse_21489_ranges(
    xml_text: str, width: int, lo_bound: int, hi_bound: int
) -> list[tuple[int, int]]:
    root = ET.fromstring(xml_text)
    out: list[tuple[int, int]] = []
    for r in root.iter("range"):
        w = int(r.get("width", "0"))
        start = int(r.get("start", "0"), 16)
        end = int(r.get("end", "0"), 16)
        if w == width and lo_bound <= start and end <= hi_bound:
            out.append((start, end + 1))
    return sorted(out)


def parse_21571_p1_l1_blocks(xml_text: str, kind: str) -> list[tuple[int, int]]:
    """Return sorted `(start, end_excl)` for P1 L1 NW/SW blocks."""
    out: list[tuple[int, int]] = []
    for m in re.finditer(r"<memory-segment\b[^>]*>", xml_text):
        tag = m.group(0)
        if 'core="P1"' not in tag:
            continue
        nm = re.search(r'name="([^"]+)"', tag)
        if not nm or not nm.group(1).startswith(f"L1 {kind} Block "):
            continue
        st = re.search(r'start="(0x[0-9A-Fa-f]+)"', tag)
        en = re.search(r'end="(0x[0-9A-Fa-f]+)"', tag)
        if st and en:
            out.append((int(st.group(1), 16), int(en.group(1), 16) + 1))
    return sorted(out)


def parse_win_defines(headers: list[str]) -> dict[str, int]:
    """Parse `#define NAME <int or alias>` from Windows SDK headers."""
    raw: dict[str, str] = {}
    for text in headers:
        for m in re.finditer(r"^\s*#define\s+([A-Z][A-Z0-9_]*)\s+([^\r\n/]+)", text, re.M):
            raw.setdefault(m.group(1), m.group(2).strip())

    def resolve(name: str, seen: set[str] | None = None) -> int:
        if name not in raw:
            raise ValueError(f"Windows SDK macro not found: {name}")
        seen = seen or set()
        if name in seen:
            raise ValueError(f"Cyclic macro definition: {name}")
        val = raw[name]
        if re.fullmatch(r"0x[0-9A-Fa-f]+|[0-9]+", val):
            return int(val, 0)
        if re.fullmatch(r"[A-Z][A-Z0-9_]*", val):
            return resolve(val, seen | {name})
        raise ValueError(f"Unsupported macro expression for {name}: {val!r}")

    out: dict[str, int] = {}
    for name in WIN_CONSTS:
        out[name] = resolve(name)
    return out


def check_cces(cces: Path, root: Path) -> list[str]:
    errors: list[str] = []
    mem214 = (cces / "System/ArchDef/ADSP-21489-memory.xml").read_text(
        encoding="utf-8", errors="replace"
    )
    mem215 = (cces / "System/ArchDef/ADSP-21571-memory.xml").read_text(
        encoding="utf-8", errors="replace"
    )
    core214 = (cces / "System/ArchDef/ADSP-214xx-core.xml").read_text(
        encoding="utf-8", errors="replace"
    )
    core215 = (cces / "System/ArchDef/ADSP-215xx-core.xml").read_text(
        encoding="utf-8", errors="replace"
    )
    dev_h = (cces / DMA_DEVICE_H).read_text(encoding="utf-8", errors="replace")
    def_h = (cces / DMA_DEF_H).read_text(encoding="utf-8", errors="replace")

    # 1. memory.rs
    memory_rs = (root / "crates/nord-sharc/src/core/memory.rs").read_text(encoding="utf-8")
    sram_lo, sram_hi = parse_rust_range(memory_rs, "SRAM_WORDS")
    v214_nw = parse_21489_ranges(mem214, 32, *NW_WINDOW)
    b215_nw = parse_21571_p1_l1_blocks(mem215, "32-bit (NW)")
    if len(b215_nw) != 4 or not all(sram_lo <= a and b <= sram_hi for a, b in b215_nw):
        errors.append(
            f"memory.rs SRAM_WORDS {sram_lo:#x}..{sram_hi:#x} missing 21571 NW blocks {b215_nw}"
        )
    # the exact bounds: the first populated 21571 block and the end of the 21489 views
    if not v214_nw or not b215_nw or (sram_lo, sram_hi) != (b215_nw[0][0], v214_nw[-1][1]):
        errors.append(
            f"memory.rs SRAM_WORDS {sram_lo:#x}..{sram_hi:#x} does not run from the first 21571 "
            f"NW block {b215_nw[:1]} to the end of the 21489 32-bit L1 views {v214_nw}"
        )

    short_lo, short_hi = parse_rust_range(memory_rs, "SHORT_WORDS")
    v214_sw = parse_21489_ranges(mem214, 16, *SW_WINDOW)
    if not v214_sw or v214_sw[0][0] != short_lo or v214_sw[-1][1] != short_hi:
        errors.append(
            f"memory.rs SHORT_WORDS {short_lo:#x}..{short_hi:#x} != 21489 16-bit L1 views {v214_sw}"
        )
    b215_sw = parse_21571_p1_l1_blocks(mem215, "16-bit (SW)")
    if len(b215_sw) != 4 or not all(short_lo <= a and b <= short_hi for a, b in b215_sw):
        errors.append(
            f"memory.rs SHORT_WORDS {short_lo:#x}..{short_hi:#x} missing 21571 SW blocks {b215_sw}"
        )

    sse = parse_rust_int(memory_rs, "MODE1_SSE")
    for label, xml in (("214xx", core214), ("215xx", core215)):
        bit, size = parse_xml_field_bit(xml, "MODE1", "SSE")
        if size != 1 or sse != (1 << bit):
            errors.append(
                f"memory.rs MODE1_SSE={sse:#x} != {label} MODE1.SSE bit {bit} (size {size})"
            )

    # 2. periph/dma.rs
    dma_rs = (root / "crates/nord-sharc/src/core/periph/dma.rs").read_text(encoding="utf-8")
    rs_offs = parse_dma_read_offsets(dma_rs)
    c_offs = parse_adi_dma_offsets(dev_h)
    for rs_name, c_name in DMA_FIELD_MAP.items():
        if rs_name not in rs_offs:
            errors.append(f"dma.rs Channel::read missing field {rs_name}")
        elif c_name not in c_offs:
            errors.append(f"ADSP_21571_device.h ADI_DMA_TypeDef missing field {c_name}")
        elif rs_offs[rs_name] != c_offs[c_name]:
            errors.append(
                f"dma.rs {rs_name} offset {rs_offs[rs_name]:#x} != {c_name} {c_offs[c_name]:#x}"
            )

    for rs_const, c_macro in DMA_BIT_CONSTS:
        got = parse_rust_int(dma_rs, rs_const)
        want = 1 << parse_c_bitpos(def_h, c_macro)
        if got != want:
            errors.append(f"dma.rs {rs_const}={got:#x} != {c_macro} ({want:#x})")

    # 3. sysregs.rs / visa/regs.rs
    regs_rs = (root / "crates/nord-sharc/src/visa/regs.rs").read_text(encoding="utf-8")
    sys6, sys7 = parse_rust_name_arrays(regs_rs)
    univ = parse_univ_regs_60_7f(core214)
    if len(univ) < MIN_UNIV_CODES:
        errors.append(
            f"ADSP-214xx-core.xml returned only {len(univ)} REG_TYPE_UNIV codes in 0x60..=0x7F"
        )
    for code, arch_name in sorted(univ.items()):
        model_name = (sys6 if (code >> 4) == 6 else sys7)[code & 15]
        if model_name != arch_name:
            errors.append(
                f"visa/regs.rs code {code:#04x}: model {model_name} != ArchDef {arch_name}"
            )

    # 4. dag_modes.rs
    dag_rs = (root / "crates/nord-sharc/src/core/dag_modes.rs").read_text(encoding="utf-8")
    dag_checks = (
        ("MODE1_BDCST9", "MODE1", "BDCST9", "BDCST9"),
        ("MODE1_BDCST1", "MODE1", "BDCST1", "BDCST1"),
        ("CB7S", "STKYX", "CB7Sx", "CB7S"),
        ("CB15S", "STKYX", "CB15Sx", "CB15S"),
    )
    for rs_const, parent, f214, f215 in dag_checks:
        got = parse_rust_int(dag_rs, rs_const)
        b214, s214 = parse_xml_field_bit(core214, parent, f214)
        b215, s215 = parse_xml_field_bit(core215, parent, f215)
        if s214 != 1 or got != (1 << b214):
            errors.append(f"dag_modes.rs {rs_const}={got:#x} != 214xx {parent}.{f214} bit {b214}")
        if s215 != 1 or got != (1 << b215):
            errors.append(f"dag_modes.rs {rs_const}={got:#x} != 215xx {parent}.{f215} bit {b215}")

    return errors


def check_winsdk(winsdk: Path, root: Path) -> list[str]:
    errors: list[str] = []
    winbase = (winsdk / "um/WinBase.h").read_text(encoding="utf-8", errors="replace")
    winnt = (winsdk / "um/winnt.h").read_text(encoding="utf-8", errors="replace")
    defs = parse_win_defines([winbase, winnt])
    win_rs = (root / "crates/nord-sharc/src/runner/rt_sched/windows.rs").read_text(encoding="utf-8")
    for name in WIN_CONSTS:
        got = parse_rust_int(win_rs, name)
        want = defs[name]
        if got != want:
            errors.append(f"windows.rs {name}={got:#x} != Windows SDK {want:#x}")
    return errors


def find_default_winsdk() -> Path:
    """`.reference/winsdk`, else the newest installed SDK version, else `.reference/winsdk`."""
    program_files = os.environ.get("ProgramFiles(x86)")
    if has_winsdk(DEFAULT_WINSDK) or not program_files:
        return DEFAULT_WINSDK
    root = Path(program_files) / "Windows Kits" / "10" / "Include"
    found = sorted((p for p in root.glob("*") if has_winsdk(p)), key=lambda p: p.name)
    return found[-1] if found else DEFAULT_WINSDK


def has_winsdk(path: Path) -> bool:
    return (path / "um/WinBase.h").is_file() and (path / "um/winnt.h").is_file()


def has_cces(path: Path) -> bool:
    return all((path / rel).is_file() for rel in (*ARCHDEF_FILES, DMA_DEVICE_H, DMA_DEF_H))


def named(option: Path | None, variable: str) -> Path | None:
    """The path the caller asked for, by option or environment variable."""
    value = os.environ.get(variable)
    return option or (Path(value) if value else None)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--cces", type=Path, help="CCES 2.12.1 install root")
    ap.add_argument("--winsdk", type=Path, help="Windows Kits/10/Include/<version> directory")
    ap.add_argument("--root", type=Path, default=REPO_ROOT, help="Repository root")
    args = ap.parse_args(argv)

    cces = named(args.cces, "NS4_CCES")
    winsdk = named(args.winsdk, "NS4_WINSDK")
    for given, present, what in ((cces, has_cces, "CCES"), (winsdk, has_winsdk, "Windows SDK")):
        if given is not None and not present(given):
            print(f"ERROR: {what} path lacks required files: {given}", file=sys.stderr)
            return 2

    errors: list[str] = []
    ran = 0
    skipped = 0
    for source, present, check, what in (
        (cces or DEFAULT_CCES, has_cces, check_cces, "CCES"),
        (winsdk or find_default_winsdk(), has_winsdk, check_winsdk, "Windows SDK"),
    ):
        if present(source):
            ran += 1
            errors.extend(check(source, args.root))
        else:
            skipped += 1
            print(f"SKIPPED: {what} not found at {source}")

    if errors:
        for e in errors:
            print(f"DIFF: {e}", file=sys.stderr)
        return 1
    if ran:
        print(f"OK: constants match the headers ({ran} source group(s), 0 differences)")
    required = os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1"
    return 1 if skipped and required else 0


if __name__ == "__main__":
    sys.exit(main())
