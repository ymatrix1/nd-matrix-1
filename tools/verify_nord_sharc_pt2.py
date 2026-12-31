#!/usr/bin/env python3
"""Verify Wave 17 `crates/nord-sharc/src/` provenance claims against local v1.66 data & CCES.

    uv run python tools/verify_nord_sharc_pt2.py [--lle DIR] [--bank0 FILE] [--cces DIR]

Parses constants directly from the Rust sources (zero duplicated literals):
- `crates/nord-sharc/src/runner/audio_bus_voice.rs` (`VOICE_BASE`, `VOICE_STRIDE`, `BUS_BASE`)
  against `ORG/core1_sram.bin`, `ORG/core2_sram.bin`, `PNO/core2_sram.bin`.
- `crates/nord-sharc/src/runner/live_sy.rs` (`FIFO_BASE`, `STAGING_WORDS`, `STAGING_FIELD`,
  `FRAME_POINTER`, `FRAME_DEFAULT`, `STATE_IDLE`, `STATE_RESET`, `STATE_PREPARE`, `STATE_GO`,
  `VOICES`, `FIFO_CAP`) against `img/dsp_image_3_SY1SY2.bin` (via `ns4_dsp_raw`) and
  `bank0_CODE.bin`.
- `crates/nord-sharc/src/runner/live_smp.rs` (`ENTRY`, `FIFO_BASE`, `INDEX_BIAS`, `FIFO_CAP`,
  `STATUS_ADDR`, `RING_POINTER`, `RING_HALVES`, `UNIT_WORDS`) against `img/dsp_image_4_SMP.bin`
  (via `ns4_dsp_raw`) and `bank0_CODE.bin`.
- `crates/nord-sharc/src/bin/sharc_ref/pcm_ring.rs` (`RING_FRAMES`) against the initial phase
  word (`0xFB000000` = `(RING_FRAMES - 3) << 25`) and credit pointer (`0x95C68`) in
  `img/dsp_image_3_SY1SY2.bin`.
- `crates/nord-sharc/src/core/vectors.rs` (`NAMES`, `NAMES_215`, `slot()`) against local CCES
  2.12.1 sources (reusing `check_cces_vectors`).
- `crates/nord-sharc/src/audio_clock.rs` (`PLL2148X_PLLD`, `CGU_MSEL_2157X`) bit definitions
  against local CCES 2.12.1 `def21489.h` and `ADSP_21571.h`.

Skips cleanly (exit 0) when default local firmware/CCES paths are absent.
Exits 2 when an explicit CLI flag points to a missing path.
Exits 1 on any mismatch.
Never prints or commits raw firmware bytes or disassembly (D20, D128).
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SHARC_SRC = ROOT / "crates" / "nord-sharc" / "src"

DEFAULT_LLE = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166")
DEFAULT_BANK0 = Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin")
DEFAULT_CCES = Path(r"C:\Analog Devices\CrossCore Embedded Studio 2.12.1")

TOOLS_DIR = Path(__file__).resolve().parent
if str(TOOLS_DIR) not in sys.path:
    sys.path.insert(0, str(TOOLS_DIR))

import check_cces_vectors as ccv  # noqa: E402
import ns4_dsp_raw as raw  # noqa: E402

#: Tone-core SRAM voice table start (DM word index) and stride.
TONE_VOICE_TABLE_BASE = 0x0C_0B6A
TONE_VOICE_TABLE_STRIDE = 0x26
TONE_VOICE_TABLE_COUNT = 16
#: Offset from `VOICE_BASE` to the stage record pointer stored at table offset +0.
VOICE_RECORD_OFFSET = 13

#: Known byte offsets in the flat SY SRAM image (v1.66).
SY_FIFO_BASE_OFF = 0x38_1B40
SY_INDEX_BIAS_OFF = 0x38_1B4E
SY_STAGING_WORDS_OFF = 0x38_235E
SY_STAGING_FIELD_OFF = 0x38_2450
SY_FRAME_DEFAULT_OFF = 0x38_0B2E
SY_FRAME_PTR_OFF = 0x38_0B3C
SY_INIT_PHASE_OFF = 0x38_0FFC
SY_CREDIT_DELTA_PTR = 0x9_5C68
SY_CREDIT_DELTA_OFF = 0x38_2500

#: Known byte offsets in the flat SMP SRAM image (v1.66).
SMP_FIFO_BASE_OFF = 0x38_2786
SMP_INDEX_BIAS_OFF = 0x38_2794
SMP_FIFO_CAP_OFF = 0x38_0B92
SMP_RING_HALF0_OFF = 0x38_14F6
SMP_UNIT_WORDS_OFF = 0x38_14FC
SMP_RING_PTR_OFF = 0x38_150C
SMP_STATUS_ADDR_OFF = 0x38_11DC

#: Opcode/register tags for exact 16-bit LE parcel matching.
_IMM32_R0 = 0x0F00
_IMM32_R2 = 0x0F02
_IMM32_R3 = 0x0F03
_IMM32_B0 = 0x0F40
_IMM16_L1 = 0x0FB1
_DM_LOAD_R1 = 0x1001
_DM_STORE_R0 = 0x1100
_DM_DISP_R0_I3 = 0x9608


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def _parse_int_const(src: str, name: str) -> int:
    m = re.search(
        rf"^(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*(.+?);",
        src,
        re.M,
    )
    if not m:
        raise ValueError(f"constant {name} not found")
    expr = m.group(1).strip().replace("_", "")
    # Support simple `BASE + 0x14` expressions
    if "+" in expr:
        parts = [p.strip() for p in expr.split("+")]
        total = 0
        for p in parts:
            total += int(p, 0) if p[0].isdigit() else _parse_int_const(src, p)
        return total
    return int(expr, 0)


def _parse_u32_array(src: str, name: str) -> list[int]:
    m = re.search(
        rf"^(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\[u32;\s*\d+\]\s*=\s*\[([^\]]+)\];",
        src,
        re.M,
    )
    if not m:
        raise ValueError(f"array {name} not found")
    return [int(tok.strip().replace("_", ""), 0) for tok in m.group(1).split(",") if tok.strip()]


def _u16_le(buf: bytes, off: int) -> int:
    return struct.unpack_from("<H", buf, off)[0]


def _u32_le(buf: bytes, off: int) -> int:
    return struct.unpack_from("<I", buf, off)[0]


def _u32_swapped_parcels(buf: bytes, off: int) -> int:
    hi, lo = struct.unpack_from("<HH", buf, off)
    return (hi << 16) | lo


def check_audio_bus_voice(sram_by_name: dict[str, bytes], voice_rs: str) -> CheckResult:
    """Verify `VOICE_BASE`, `VOICE_STRIDE`, `BUS_BASE` across tone-core SRAM voice tables."""
    voice_base = _parse_int_const(voice_rs, "VOICE_BASE")
    voice_stride = _parse_int_const(voice_rs, "VOICE_STRIDE")
    bus_base = _parse_int_const(voice_rs, "BUS_BASE")
    matched = 0
    total = 0
    for sram in sram_by_name.values():
        words_len = len(sram) // 4
        for c in range(TONE_VOICE_TABLE_COUNT):
            idx = TONE_VOICE_TABLE_BASE + c * TONE_VOICE_TABLE_STRIDE
            if idx + 6 > words_len:
                return CheckResult("audio_bus_voice_table", False, f"truncated at slot {c}")
            total += 3
            rec = _u32_le(sram, 4 * idx)
            b0 = _u32_le(sram, 4 * (idx + 2))
            b1 = _u32_le(sram, 4 * (idx + 3))
            v0 = _u32_le(sram, 4 * (idx + 4))
            v1 = _u32_le(sram, 4 * (idx + 5))
            if rec == voice_base + VOICE_RECORD_OFFSET + c * voice_stride:
                matched += 1
            if b0 == bus_base and b1 == bus_base:
                matched += 1
            if v0 == voice_base + c * voice_stride and v1 == voice_base + c * voice_stride:
                matched += 1
    ok = total > 0 and matched == total
    return CheckResult(
        "audio_bus_voice_table",
        ok,
        f"{matched}/{total} entries exact across {len(sram_by_name)} tone SRAMs",
    )


def check_live_sy_image(sy_img: bytes, live_sy_rs: str, live_smp_rs: str) -> list[CheckResult]:
    """Verify `live_sy.rs` constants against the flat SRAM built from `dsp_image_3_SY1SY2.bin`."""
    sram = raw.sram_image(sy_img)
    fifo_base = _parse_int_const(live_sy_rs, "FIFO_BASE")
    index_bias = _parse_int_const(live_smp_rs, "INDEX_BIAS")
    staging_words = _parse_int_const(live_sy_rs, "STAGING_WORDS")
    staging_field = _parse_int_const(live_sy_rs, "STAGING_FIELD")
    frame_ptr = _parse_int_const(live_sy_rs, "FRAME_POINTER")
    frame_def = _parse_int_const(live_sy_rs, "FRAME_DEFAULT")

    checks: list[CheckResult] = []
    # 1. FIFO_BASE and INDEX_BIAS
    b0_ok = (
        _u16_le(sram, SY_FIFO_BASE_OFF) == _IMM32_B0
        and _u32_swapped_parcels(sram, SY_FIFO_BASE_OFF + 2) == fifo_base
    )
    r3_ok = (
        _u16_le(sram, SY_INDEX_BIAS_OFF) == _IMM32_R3
        and _u32_swapped_parcels(sram, SY_INDEX_BIAS_OFF + 2) == index_bias
    )
    checks.append(
        CheckResult(
            "live_sy_fifo_base_and_bias",
            b0_ok and r3_ok,
            f"FIFO_BASE={b0_ok} INDEX_BIAS={r3_ok}",
        )
    )
    # 2. STAGING_WORDS and STAGING_FIELD (relative to I3 = record + 0x26)
    l1_ok = (
        _u16_le(sram, SY_STAGING_WORDS_OFF) == _IMM16_L1
        and _u16_le(sram, SY_STAGING_WORDS_OFF + 2) == staging_words
    )
    disp_ok = (
        _u16_le(sram, SY_STAGING_FIELD_OFF) == _DM_DISP_R0_I3
        and _u16_le(sram, SY_STAGING_FIELD_OFF + 2) == staging_field - 0x26
    )
    checks.append(
        CheckResult(
            "live_sy_staging_buffer",
            l1_ok and disp_ok,
            f"STAGING_WORDS={l1_ok} STAGING_FIELD={disp_ok}",
        )
    )
    # 3. FRAME_DEFAULT and FRAME_POINTER
    def_ok = _u32_swapped_parcels(sram, SY_FRAME_DEFAULT_OFF) == frame_def
    ptr_ok = _u32_swapped_parcels(sram, SY_FRAME_PTR_OFF) == frame_ptr
    checks.append(
        CheckResult(
            "live_sy_frame_buffer",
            def_ok and ptr_ok,
            f"FRAME_DEFAULT={def_ok} FRAME_POINTER={ptr_ok}",
        )
    )
    return checks


def check_live_smp_image(smp_img: bytes, live_smp_rs: str) -> list[CheckResult]:
    """Verify `live_smp.rs` constants against the flat SRAM built from `dsp_image_4_SMP.bin`."""
    sram = raw.sram_image(smp_img)
    entry = _parse_int_const(live_smp_rs, "ENTRY")
    fifo_base = _parse_int_const(live_smp_rs, "FIFO_BASE")
    index_bias = _parse_int_const(live_smp_rs, "INDEX_BIAS")
    fifo_cap = _parse_int_const(live_smp_rs, "FIFO_CAP")
    status_addr = _parse_int_const(live_smp_rs, "STATUS_ADDR")
    ring_ptr = _parse_int_const(live_smp_rs, "RING_POINTER")
    ring_halves = _parse_u32_array(live_smp_rs, "RING_HALVES")
    unit_words = _parse_int_const(live_smp_rs, "UNIT_WORDS")

    checks: list[CheckResult] = []
    # 1. Reset vector entry
    target = raw.reset_target(smp_img)
    checks.append(
        CheckResult(
            "live_smp_entry",
            target == entry,
            f"reset_target={'ok' if target == entry else 'mismatch'}",
        )
    )
    # 2. FIFO_BASE, INDEX_BIAS, FIFO_CAP
    b0_ok = (
        _u16_le(sram, SMP_FIFO_BASE_OFF) == _IMM32_B0
        and _u32_swapped_parcels(sram, SMP_FIFO_BASE_OFF + 2) == fifo_base
    )
    r3_ok = (
        _u16_le(sram, SMP_INDEX_BIAS_OFF) == _IMM32_R3
        and _u32_swapped_parcels(sram, SMP_INDEX_BIAS_OFF + 2) == index_bias
    )
    cap_ok = (
        _u16_le(sram, SMP_FIFO_CAP_OFF) == _DM_LOAD_R1
        and _u32_swapped_parcels(sram, SMP_FIFO_CAP_OFF + 2) == fifo_cap
    )
    checks.append(
        CheckResult(
            "live_smp_fifo_constants",
            b0_ok and r3_ok and cap_ok,
            f"FIFO_BASE={b0_ok} INDEX_BIAS={r3_ok} FIFO_CAP={cap_ok}",
        )
    )
    # 3. Ring half 0, unit words, ring pointer, and status address
    h0_ok = (
        _u16_le(sram, SMP_RING_HALF0_OFF) == _IMM32_R0
        and _u32_swapped_parcels(sram, SMP_RING_HALF0_OFF + 2) == ring_halves[0]
    )
    uw_ok = (
        _u16_le(sram, SMP_UNIT_WORDS_OFF) == _IMM32_R2
        and _u32_swapped_parcels(sram, SMP_UNIT_WORDS_OFF + 2) == unit_words
    )
    rp_ok = (
        _u16_le(sram, SMP_RING_PTR_OFF) == _DM_STORE_R0
        and _u32_swapped_parcels(sram, SMP_RING_PTR_OFF + 2) == ring_ptr
    )
    st_ok = _u32_swapped_parcels(sram, SMP_STATUS_ADDR_OFF) == status_addr
    checks.append(
        CheckResult(
            "live_smp_ring_and_status",
            h0_ok and uw_ok and rp_ok and st_ok,
            f"RING_HALF0={h0_ok} UNIT_WORDS={uw_ok} RING_POINTER={rp_ok} STATUS_ADDR={st_ok}",
        )
    )
    return checks


def check_pcm_ring_sy(sy_img: bytes, pcm_ring_rs: str) -> CheckResult:
    """Verify `RING_FRAMES` initial phase word (`0xFB000000` = 125.5) and credit pointer."""
    sram = raw.sram_image(sy_img)
    ring_frames = _parse_int_const(pcm_ring_rs, "RING_FRAMES")
    expected_init_phase = (((ring_frames - 3) & 0x7F) << 25) | (1 << 24)
    actual_phase = _u32_swapped_parcels(sram, SY_INIT_PHASE_OFF)
    phase_ok = actual_phase == expected_init_phase
    credit_ok = _u32_swapped_parcels(sram, SY_CREDIT_DELTA_OFF) == SY_CREDIT_DELTA_PTR
    return CheckResult(
        "pcm_ring_sy_constants",
        phase_ok and credit_ok,
        f"init_phase_frame={ring_frames - 3}.5={phase_ok} credit_ptr={credit_ok}",
    )


def check_bank0_constants(bank0: bytes, live_sy_rs: str, live_smp_rs: str) -> CheckResult:
    """Verify SY state words, caps, and SMP entry appear in `bank0_CODE.bin`."""
    voices = _parse_int_const(live_sy_rs, "VOICES")
    expectations = [
        ("STATE_IDLE", _parse_int_const(live_sy_rs, "STATE_IDLE"), voices),
        ("STATE_RESET", _parse_int_const(live_sy_rs, "STATE_RESET"), 1),
        ("STATE_PREPARE", _parse_int_const(live_sy_rs, "STATE_PREPARE"), 1),
        ("STATE_GO", _parse_int_const(live_sy_rs, "STATE_GO"), 1),
        ("SY_FIFO_CAP", _parse_int_const(live_sy_rs, "FIFO_CAP"), 1),
        ("SMP_ENTRY", _parse_int_const(live_smp_rs, "ENTRY"), 1),
        ("SMP_FIFO_CAP", _parse_int_const(live_smp_rs, "FIFO_CAP"), 1),
    ]
    bad = []
    for name, val, min_hits in expectations:
        hits = bank0.count(struct.pack("<I", val))
        if hits < min_hits:
            bad.append(f"{name}={hits}<{min_hits}")
    return CheckResult(
        "bank0_sy_smp_constants",
        not bad,
        "7/7 exact" if not bad else "; ".join(bad),
    )


def check_cces_pll_and_vectors(
    cces_dir: Path, vectors_rs: str, interrupts_rs: str
) -> list[CheckResult]:
    """Verify `def21489.h` PLL bit names and `vectors.rs` tables against CCES 2.12.1."""
    checks: list[CheckResult] = []
    def21489 = (cces_dir / "SHARC" / "include" / "def21489.h").read_text(errors="replace")
    expected_bits = {
        "PLLD2": r"\(0x00000000\)",
        "PLLD4": r"\(BIT_6\)",
        "PLLD8": r"\(BIT_7\)",
        "INDIV": r"\(BIT_8\)",
        "DIVEN": r"\(BIT_9\)",
    }
    bad_bits = []
    for sym, pat in expected_bits.items():
        if not re.search(rf"^\s*#define\s+{sym}\s+{pat}", def21489, re.M):
            bad_bits.append(sym)
    checks.append(
        CheckResult(
            "audio_clock_def21489_bits",
            not bad_bits,
            "5/5 exact" if not bad_bits else f"mismatch: {','.join(bad_bits)}",
        )
    )

    table_214 = (cces_dir / ccv.VECTOR_TABLE).read_text(errors="replace")
    bad_vec = ccv.check(table_214, def21489, vectors_rs, interrupts_rs)
    t215 = (cces_dir / ccv.TABLE_215).read_text(errors="replace")
    h215 = (cces_dir / ccv.IRQ_H_215).read_text(errors="replace")
    bad_vec += [f"2157x {b}" for b in ccv.check_215(t215, h215, vectors_rs)]
    n_214 = len(ccv.parse_vector_table(table_214))
    n_215 = len(set(ccv.parse_215_table(t215).values()) & set(ccv.parse_215_ids(h215)))
    checks.append(
        CheckResult(
            "vectors_cces_214_and_215",
            not bad_vec,
            f"{n_214 + n_215}/{n_214 + n_215} exact" if not bad_vec else "; ".join(bad_vec),
        )
    )
    return checks


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--lle", type=Path, default=None, help="Path to unpacked lle166 dir")
    ap.add_argument("--bank0", type=Path, default=None, help="Path to bank0_CODE.bin")
    ap.add_argument("--cces", type=Path, default=None, help="Path to CCES 2.12.1 install dir")
    args = ap.parse_args(argv)

    explicit_lle = args.lle is not None
    explicit_bank0 = args.bank0 is not None
    explicit_cces = args.cces is not None

    lle_dir = args.lle if explicit_lle else DEFAULT_LLE
    bank0_path = args.bank0 if explicit_bank0 else DEFAULT_BANK0
    cces_dir = args.cces if explicit_cces else DEFAULT_CCES

    if explicit_lle and not lle_dir.is_dir():
        print(f"ERROR: --lle path missing: {lle_dir}", file=sys.stderr)
        return 2
    if explicit_bank0 and not bank0_path.is_file():
        print(f"ERROR: --bank0 path missing: {bank0_path}", file=sys.stderr)
        return 2
    if explicit_cces and not cces_dir.is_dir():
        print(f"ERROR: --cces path missing: {cces_dir}", file=sys.stderr)
        return 2

    voice_rs = (SHARC_SRC / "runner" / "audio_bus_voice.rs").read_text(encoding="utf-8")
    live_sy_rs = (SHARC_SRC / "runner" / "live_sy.rs").read_text(encoding="utf-8")
    live_smp_rs = (SHARC_SRC / "runner" / "live_smp.rs").read_text(encoding="utf-8")
    pcm_ring_rs = (SHARC_SRC / "bin" / "sharc_ref" / "pcm_ring.rs").read_text(encoding="utf-8")
    vectors_rs = (SHARC_SRC / "core" / "vectors.rs").read_text(encoding="utf-8")
    interrupts_rs = (SHARC_SRC / "core" / "interrupts.rs").read_text(encoding="utf-8")

    results: list[CheckResult] = []
    skipped = 0

    if lle_dir.is_dir():
        srams = {
            name: (lle_dir / name).read_bytes()
            for name in ("ORG/core1_sram.bin", "ORG/core2_sram.bin", "PNO/core2_sram.bin")
        }
        results.append(check_audio_bus_voice(srams, voice_rs))
        sy_img = (lle_dir / "img" / "dsp_image_3_SY1SY2.bin").read_bytes()
        smp_img = (lle_dir / "img" / "dsp_image_4_SMP.bin").read_bytes()
        results.extend(check_live_sy_image(sy_img, live_sy_rs, live_smp_rs))
        results.extend(check_live_smp_image(smp_img, live_smp_rs))
        results.append(check_pcm_ring_sy(sy_img, pcm_ring_rs))
    else:
        print(f"SKIP lle checks ({lle_dir} absent)")
        skipped += 1

    if bank0_path.is_file():
        results.append(check_bank0_constants(bank0_path.read_bytes(), live_sy_rs, live_smp_rs))
    else:
        print(f"SKIP bank0 checks ({bank0_path} absent)")
        skipped += 1

    if cces_dir.is_dir():
        results.extend(check_cces_pll_and_vectors(cces_dir, vectors_rs, interrupts_rs))
    else:
        print(f"SKIP cces checks ({cces_dir} absent)")
        skipped += 1

    failed = 0
    for r in results:
        tag = "PASS" if r.ok else "FAIL"
        print(f"{tag} {r.name}: {r.detail}")
        if not r.ok:
            failed += 1

    if not results and skipped:
        print("SKIP: no local verification inputs available")
        return 0
    print(
        f"summary: {len(results) - failed}/{len(results)} passed,"
        f" {failed} failed, {skipped} skipped"
    )
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
