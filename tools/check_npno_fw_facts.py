"""Verify `.npno` header facts of `crates/nord-core/src/piano/npno_level/fw_facts.rs`.

The offsets, flags and release law constants are read from the Rust sources.

Checks across the factory backup (`.ns4b`, all 38 `.npno` files) and optionally the unpacked
OS v1.66 ARM image (`bank0_CODE.bin`). Exits 0 with a `SKIPPED` message when the bank is absent.
"""

from __future__ import annotations

import os
import re
import struct
import sys
import zipfile
from collections import Counter
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NPNO_LEVEL_RS = ROOT / "crates/nord-core/src/piano/npno_level.rs"
FW_FACTS_RS = ROOT / "crates/nord-core/src/piano/npno_level/fw_facts.rs"


def rust_const(path: Path, name: str) -> float:
    """Value of a numeric `const NAME: type = value;` in a Rust file."""
    m = re.search(
        rf"\bconst\s+{name}\s*:\s*\w+\s*=\s*(0x[0-9A-Fa-f_]+|[0-9_.]+)\s*;",
        path.read_text(encoding="utf-8"),
    )
    if not m:
        raise ValueError(f"constant {name} not found in {path}")
    text = m.group(1).replace("_", "")
    return int(text, 16) if text.startswith("0x") else float(text)


VERSION_V6 = int(rust_const(FW_FACTS_RS, "VERSION_V6"))
VERSION_OFFSETS = (0x30, 0x42, 0x648)
COUNTS = int(rust_const(NPNO_LEVEL_RS, "COUNTS"))
CLASS_BYTE = int(rust_const(NPNO_LEVEL_RS, "CLASS_BYTE"))
CLASS_HARPSICHORD = int(rust_const(FW_FACTS_RS, "CLASS_HARPSICHORD"))
KEYMAP = int(rust_const(NPNO_LEVEL_RS, "KEYMAP"))
KEY_RELEASE_CODE = int(rust_const(FW_FACTS_RS, "KEY_RELEASE_CODE"))
SOFT_FLAG = int(rust_const(FW_FACTS_RS, "SOFT_FLAG"))
RELEASE_TYPE = int(rust_const(FW_FACTS_RS, "RELEASE_TYPE"))
STRING_RES_FLAG = int(rust_const(FW_FACTS_RS, "STRING_RES_FLAG"))
B_KEY_UP_SOFT = int(rust_const(FW_FACTS_RS, "B_KEY_UP_SOFT"))
B_KEY_UP_SOFT_CLEAR_LEN = COUNTS - B_KEY_UP_SOFT  # bytes before COUNTS
HEADER_LEN = 0x756

KNOWN_CLASSES = frozenset({1, 2, 3, 4, 5, 6, 7, 14, 15, 16})
EXPECTED_FILES = 38
EXPECTED_HARPSICHORD = 3
EXPECTED_SOFT_ZERO = 7
EXPECTED_RELEASE_TYPES = {0: 21, 1: 5, 2: 12}
EXPECTED_STRING_RES_ZERO = 21
MAX_FACTORY_KEY_CODE = 57
MIN_FACTORY_KEY_CODE = 13

# Release law constants of `fw_facts.rs`.
REF_TAU_S = rust_const(FW_FACTS_RS, "REF_TAU_S")
REF_CODE = rust_const(FW_FACTS_RS, "REF_CODE")
MAX_TAU_S = rust_const(FW_FACTS_RS, "MAX_TAU_S")

# ARM v1.66 `F16` release times (ms) from `tools/arm_piano_release_time.py` / `fw_facts.rs`.
ARM_RELEASE_MS: tuple[tuple[int, float], ...] = (
    (13, 0.9856),
    (16, 1.392),
    (30, 6.977),
    (33, 9.855),
    (46, 44.018),
    (49, 62.183),
    (55, 124.07),
    (58, 175.2),
    (70, 696.47),
    (73, 983.57),
    (77, 1558.65),
    (80, 2196.29),
    (83, 3092.4),
    (100, 21475.03),
)

ARM_BASE = 0xC000_0000
STRING_RES_SOUND_OFFSET = 0x641C
STRING_RES_GATES: tuple[tuple[int, int, int, int], ...] = (
    (0xC00B_D7DC, 0xC00B_D7E0, 0xC00B_D7E4, 0xC00B_D7E8),
    (0xC00A_F0FC, 0xC00A_F100, 0xC00A_F104, 0xC00A_F108),
)

DEFAULT_BANK = Path(".reference/Nord Stage 4 Factory Restore RevK v1.66.ns4b")
DEFAULT_CODE = Path("target/fw_unpacked/bank0_CODE.bin")


def tau_of_code(code: int) -> float:
    """Release time constant (seconds) for a firmware release code."""
    return min(REF_TAU_S * (2.0 ** ((code - REF_CODE) / 6.0)), MAX_TAU_S)


def check_release_law(max_rel_err: float = 0.0222) -> tuple[bool, float, int]:
    """Check `tau_of_code` against the ARM `F16` release times."""
    worst_err = 0.0
    worst_code = -1
    for code, arm_ms in ARM_RELEASE_MS:
        got_ms = tau_of_code(code) * 1000.0
        err = abs(got_ms / arm_ms - 1.0)
        if err > worst_err:
            worst_err = err
            worst_code = code
    return worst_err < max_rel_err, worst_err, worst_code


def _arm_imm12(insn: int) -> int:
    imm8 = insn & 0xFF
    rot = ((insn >> 8) & 0xF) * 2
    return ((imm8 >> rot) | (imm8 << (32 - rot))) & 0xFFFFFFFF if rot else imm8


def check_arm_string_res_gate(code: bytes, base: int = ARM_BASE) -> tuple[bool, str]:
    """Verify the two ARM String Res gate sites load `sound + 0x641C` and skip on zero."""
    for add_pc, ldrb_pc, cmp_pc, beq_pc in STRING_RES_GATES:
        if max(add_pc, ldrb_pc, cmp_pc, beq_pc) - base + 4 > len(code):
            return False, f"code buffer too short for {beq_pc:#x}"
        add_insn = struct.unpack_from("<I", code, add_pc - base)[0]
        ldrb_insn = struct.unpack_from("<I", code, ldrb_pc - base)[0]
        cmp_insn = struct.unpack_from("<I", code, cmp_pc - base)[0]
        beq_insn = struct.unpack_from("<I", code, beq_pc - base)[0]
        offset = _arm_imm12(add_insn) + (ldrb_insn & 0xFFF)
        if offset != STRING_RES_SOUND_OFFSET:
            return (
                False,
                f"offset at {ldrb_pc:#x} is {offset:#x}, want {STRING_RES_SOUND_OFFSET:#x}",
            )
        if _arm_imm12(cmp_insn) != 0:
            return False, f"cmp immediate at {cmp_pc:#x} is not 0"
        if (beq_insn >> 24) != 0x0A:
            return False, f"branch at {beq_pc:#x} is not beq"
    return True, f"offset={STRING_RES_SOUND_OFFSET:#x} sites={len(STRING_RES_GATES)}"


@dataclass
class FwFactsReport:
    files: int = 0
    bad_version: int = 0
    unknown_class: int = 0
    harpsichords: int = 0
    bad_soft_flag: int = 0
    soft_zero: int = 0
    bad_release_type: int = 0
    release_types: Counter[int] = field(default_factory=Counter)
    bad_string_res_flag: int = 0
    string_res_zero: int = 0
    krc_min: int = 255
    krc_max: int = 0
    max_mapped_note: int = 0
    short_headers: int = 0

    def ok(self, *, expect_factory_counts: bool = True) -> bool:
        basic = (
            self.files > 0
            and self.short_headers == 0
            and self.bad_version == 0
            and self.unknown_class == 0
            and self.bad_soft_flag == 0
            and self.bad_release_type == 0
            and self.bad_string_res_flag == 0
            and self.krc_min >= MIN_FACTORY_KEY_CODE
            and self.krc_max <= MAX_FACTORY_KEY_CODE
            and self.max_mapped_note < B_KEY_UP_SOFT_CLEAR_LEN
        )
        if not expect_factory_counts:
            return basic
        return (
            basic
            and self.files == EXPECTED_FILES
            and self.harpsichords == EXPECTED_HARPSICHORD
            and self.soft_zero == EXPECTED_SOFT_ZERO
            and dict(self.release_types) == EXPECTED_RELEASE_TYPES
            and self.string_res_zero == EXPECTED_STRING_RES_ZERO
        )

    def format_line(self) -> str:
        rel = dict(sorted(self.release_types.items()))
        return (
            f"files={self.files} bad_ver={self.bad_version} harpsi={self.harpsichords} "
            f"soft0={self.soft_zero} rel={rel} sr0={self.string_res_zero} "
            f"krc={self.krc_min}..{self.krc_max} max_note={self.max_mapped_note} "
            f"b_soft_clear={B_KEY_UP_SOFT_CLEAR_LEN}"
        )


def check_bank(path: Path) -> FwFactsReport:
    """Validate `.npno` header facts across every `.npno` member in the `.ns4b` zip archive."""
    rep = FwFactsReport()
    with zipfile.ZipFile(path) as zf:
        npnos = sorted(n for n in zf.namelist() if n.lower().endswith(".npno"))
        for name in npnos:
            with zf.open(name) as fh:
                hdr = fh.read(HEADER_LEN)
            if len(hdr) < HEADER_LEN:
                rep.short_headers += 1
                continue
            rep.files += 1
            if any(struct.unpack_from(">H", hdr, off)[0] != VERSION_V6 for off in VERSION_OFFSETS):
                rep.bad_version += 1
            cls = hdr[CLASS_BYTE]
            if cls not in KNOWN_CLASSES:
                rep.unknown_class += 1
            if cls == CLASS_HARPSICHORD:
                rep.harpsichords += 1
            sf = hdr[SOFT_FLAG]
            if sf not in (0, 1):
                rep.bad_soft_flag += 1
            elif sf == 0:
                rep.soft_zero += 1
            rt = hdr[RELEASE_TYPE]
            if rt not in (0, 1, 2):
                rep.bad_release_type += 1
            else:
                rep.release_types[rt] += 1
            sr = hdr[STRING_RES_FLAG]
            if sr not in (0, 1):
                rep.bad_string_res_flag += 1
            elif sr == 0:
                rep.string_res_zero += 1
            krc = hdr[KEY_RELEASE_CODE : KEY_RELEASE_CODE + 128]
            rep.krc_min = min(rep.krc_min, min(krc))
            rep.krc_max = max(rep.krc_max, max(krc))
            km = hdr[KEYMAP : KEYMAP + 128]
            for note, root in enumerate(km):
                if root != 0xFF and note > rep.max_mapped_note:
                    rep.max_mapped_note = note
    return rep


def main(argv: list[str] | None = None) -> int:
    args = sys.argv[1:] if argv is None else argv
    bank = Path(args[0]) if args else Path(os.environ.get("NS4_FACTORY_BACKUP", DEFAULT_BANK))
    code_path = (
        Path(args[1]) if len(args) > 1 else Path(os.environ.get("NS4_BANK0_CODE", DEFAULT_CODE))
    )
    law_ok, worst_err, worst_code = check_release_law()
    print(f"release_law ok={law_ok} max_err={worst_err * 100:.3f}% at_code={worst_code}")
    if not law_ok:
        return 1
    if not bank.is_file():
        print(f"SKIPPED: factory bank not found at {bank}")
        return 0
    rep = check_bank(bank)
    print(rep.format_line())
    ok = rep.ok()
    if code_path.is_file():
        gate_ok, detail = check_arm_string_res_gate(code_path.read_bytes())
        print(f"arm_string_res_gate ok={gate_ok} {detail}")
        ok = ok and gate_ok
    else:
        print(f"SKIPPED: bank0_CODE.bin not found at {code_path}")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
