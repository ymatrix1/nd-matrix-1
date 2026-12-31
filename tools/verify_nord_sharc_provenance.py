#!/usr/bin/env python3
"""Wave 16 verifier for provenance claims in `crates/nord-sharc/src/`.

Parses constants directly from the Rust source files (zero duplicated literals) and checks
them against the local git-ignored v1.66 firmware images and boot log:
- `crates/nord-sharc/src/core/sdram.rs`: `BASE`, `WORDS`, `LOADER_BASE` vs FX/PNO/ORG LDR
  L2 blocks and FX Core 1 / Core 2 reverb line pointers in SRAM.
- `crates/nord-sharc/src/core/periph/ringdma.rs`: `CHAINS`, `DMA_BASE` vs PNO Core 1 SRAM
  Leslie chain head records (superseded D126 model; values only).
- `crates/nord-sharc/src/core/periph/fir_accel.rs`: `DMA_BASE`, `DMA_TAG_MASK`, `DMA_WORD_MASK`,
  `TCB_WORDS` vs the 4-TCB circular FIR0 chain in PNO Core 1 SRAM.
- `crates/nord-sharc/src/core/periph/epchain.rs`: `ADDR_MASK`, `TCB_ALIAS` vs the ARM init
  script record at `bank0_CODE@0xC05038BC` (68 slots x 3 TCBs = 204 TCBs).
- `crates/nord-sharc/src/runner/pcm_feed.rs`: `ZONE_BLOCK`, `ZONE_STRIDE`, `UNITY_WORD` vs
  the 56 SY boot writes of `0.05f32` in `boot_log.jsonl`.
- `crates/nord-sharc/src/runner/live_presets.rs` and `crates/nord-sharc/src/runner/fx_run.rs`:
  preset entry addresses vs LDR `SECTION`/`FINAL` headers in `dsp_image_{0_FX,1_PNO,2_ORG}.bin`.

When the default local firmware paths are absent, checks print `SKIP` and the script exits 0.
When an explicit CLI flag points to a missing path, the script exits non-zero.
No firmware bytes or disassembly are printed or stored (D20/D128).
"""

from __future__ import annotations

import argparse
import json
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_dsp_ldr  # noqa: E402

REPO = Path(__file__).resolve().parent.parent
SHARC_SRC = REPO / "crates" / "nord-sharc" / "src"

DEFAULT_LLE_DIR = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166")
DEFAULT_BANK0 = DEFAULT_LLE_DIR / "arm" / "bank0_CODE.bin"
DEFAULT_BOOT_LOG = DEFAULT_LLE_DIR / "boot_log.jsonl"

# ARM init script record offset for the SY1SY2 68 x 3 TCB static chain (bank0_CODE@0xC05038BC).
EPCHAIN_INIT_OFFSET = 0x5038BC
EPCHAIN_INIT_TYPE = 4
EPCHAIN_INIT_WORDS = 1224
EPCHAIN_SLOTS = 68
EPCHAIN_TCBS_PER_SLOT = 3
EPCHAIN_TCB_WORDS = 6
EPCHAIN_DM_BASE = 0xB6003

# PNO Core 1 FIR0 4-TCB circular chain top addresses (v1.66 SRAM).
FIR_TCB_TOPS: tuple[int, ...] = (0xE31F2, 0xE31FF, 0xE35EA, 0xE35F7)
FIR_EXPECTED_NEXT_OFFSET = -12  # CP is at top - 12

# FX L2 zero-fill block expectations (5 reverb lines x 0x5000 words x 4 bytes).
FX_L2_ZERO_BYTES = 5 * 0x5000 * 4
FX_CORE1_L2_ADDR = 0x2001_0000
FX_CORE2_L2_ADDR = 0x2008_0000
FX_CORE1_REVERB_BASE = 0x0800_4000
FX_CORE2_REVERB_BASE = 0x0802_0000
FX_REVERB_STRIDE = 0x5000
FX_REVERB_LINES = 5

# SY voice pairs initialized to UNITY_WORD in boot_log.jsonl.
SY_VOICE_PAIRS = 28


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def _parse_int_const(source: str, name: str) -> int:
    m = re.search(
        rf"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*u32\s*=\s*(0x[0-9a-fA-F_]+|\d+)\s*;",
        source,
        re.MULTILINE,
    )
    if not m:
        raise ValueError(f"could not parse u32 const {name}")
    return int(m.group(1).replace("_", ""), 0)


def _parse_u32_array_const(source: str, name: str) -> list[int]:
    m = re.search(
        rf"^\s*(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\[u32;\s*\d+\]\s*=\s*\[([^\]]+)\]\s*;",
        source,
        re.MULTILINE,
    )
    if not m:
        raise ValueError(f"could not parse [u32; N] const {name}")
    return [int(tok.replace("_", ""), 0) for tok in re.findall(r"0x[0-9a-fA-F_]+|\d+", m.group(1))]


def parse_sdram_consts(source: str) -> dict[str, int]:
    return {
        "BASE": _parse_int_const(source, "BASE"),
        "WORDS": _parse_int_const(source, "WORDS"),
        "LOADER_BASE": _parse_int_const(source, "LOADER_BASE"),
    }


def parse_ringdma_consts(source: str) -> dict[str, int | list[int]]:
    return {
        "CHAINS": _parse_u32_array_const(source, "CHAINS"),
        "DMA_BASE": _parse_int_const(source, "DMA_BASE"),
    }


def parse_fir_accel_consts(source: str) -> dict[str, int]:
    return {
        "DMA_BASE": _parse_int_const(source, "DMA_BASE"),
        "DMA_TAG_MASK": _parse_int_const(source, "DMA_TAG_MASK"),
        "DMA_WORD_MASK": _parse_int_const(source, "DMA_WORD_MASK"),
        "TCB_WORDS": _parse_int_const(source, "TCB_WORDS"),
    }


def parse_epchain_consts(source: str) -> dict[str, int]:
    return {
        "ADDR_MASK": _parse_int_const(source, "ADDR_MASK"),
        "TCB_ALIAS": _parse_int_const(source, "TCB_ALIAS"),
    }


def parse_pcm_feed_consts(source: str) -> dict[str, int]:
    return {
        "ZONE_BLOCK": _parse_int_const(source, "ZONE_BLOCK"),
        "ZONE_STRIDE": _parse_int_const(source, "ZONE_STRIDE"),
        "UNITY_WORD": _parse_int_const(source, "UNITY_WORD"),
    }


def parse_preset_entries(live_presets_src: str, fx_run_src: str) -> dict[str, int]:
    out: dict[str, int] = {}
    for fn_name in ("pno_preset", "org_preset", "org1_preset"):
        m = re.search(
            rf"pub\s+fn\s+{fn_name}\s*\(\)\s*->\s*Preset\s*\{{.*?entry:\s*(0x[0-9a-fA-F_]+)",
            live_presets_src,
            re.DOTALL,
        )
        if not m:
            raise ValueError(f"could not parse entry for {fn_name}")
        out[fn_name] = int(m.group(1).replace("_", ""), 16)
    for const_name in ("FX1", "FX2"):
        m = re.search(
            rf"pub\s+const\s+{const_name}\s*:\s*FxCore\s*=\s*FxCore\s*\{{.*?entry:\s*(0x[0-9a-fA-F_]+)",
            fx_run_src,
            re.DOTALL,
        )
        if not m:
            raise ValueError(f"could not parse entry for {const_name}")
        out[const_name] = int(m.group(1).replace("_", ""), 16)
    return out


def verify_sdram(
    consts: dict[str, int],
    ldr_images: dict[str, bytes],
    fx_srams: dict[int, bytes],
) -> list[CheckResult]:
    base = consts["BASE"]
    words = consts["WORDS"]
    loader_base = consts["LOADER_BASE"]
    loader_end = loader_base + 4 * words
    results: list[CheckResult] = []

    # Every L2 block in FX, PNO, ORG must lie inside [LOADER_BASE, LOADER_BASE + 4 * WORDS).
    l2_total = 0
    l2_bad = 0
    fx_zero_seen: dict[int, int] = {}
    for img_name, blob in ldr_images.items():
        blocks, end = ns4_dsp_ldr.parse_blocks(blob)
        if end != len(blob):
            results.append(
                CheckResult(
                    f"sdram.{img_name}.parse", False, f"parsed {end}/{len(blob)} bytes of LDR"
                )
            )
            return results
        for b in blocks:
            if 0x2000_0000 <= b.address < 0x2010_0000:
                l2_total += 1
                if not (loader_base <= b.address and b.address + b.count <= loader_end):
                    l2_bad += 1
                if img_name == "FX" and b.kind == ns4_dsp_ldr.ZERO:
                    fx_zero_seen[b.address] = b.count
    results.append(
        CheckResult(
            "sdram.l2_bounds",
            l2_total > 0 and l2_bad == 0,
            f"L2 blocks inside window: {l2_total - l2_bad}/{l2_total}",
        )
    )
    fx_zero_ok = (
        fx_zero_seen.get(FX_CORE1_L2_ADDR) == FX_L2_ZERO_BYTES
        and fx_zero_seen.get(FX_CORE2_L2_ADDR) == FX_L2_ZERO_BYTES
    )
    results.append(
        CheckResult(
            "sdram.fx_zero_fill",
            fx_zero_ok,
            f"FX L2 zero-fills: c1={fx_zero_seen.get(FX_CORE1_L2_ADDR)} "
            f"c2={fx_zero_seen.get(FX_CORE2_L2_ADDR)} (expected {FX_L2_ZERO_BYTES} each)",
        )
    )

    # Reverb line pointers in FX Core 1 and Core 2 SRAM map cleanly via loader_addr().
    ptr_ok = 0
    ptr_total = FX_REVERB_LINES * 2
    for core, rev_base, l2_addr in (
        (1, FX_CORE1_REVERB_BASE, FX_CORE1_L2_ADDR),
        (2, FX_CORE2_REVERB_BASE, FX_CORE2_L2_ADDR),
    ):
        sram = fx_srams[core]
        nwords = len(sram) // 4
        sram_words = struct.unpack(f"<{nwords}I", sram[: nwords * 4])
        word_set = set(sram_words)
        for k in range(FX_REVERB_LINES):
            w_addr = rev_base + FX_REVERB_STRIDE * k
            mapped = loader_base + 4 * (w_addr - base)
            expected_mapped = l2_addr + 4 * FX_REVERB_STRIDE * k
            if mapped == expected_mapped and w_addr in word_set:
                ptr_ok += 1
    results.append(
        CheckResult(
            "sdram.fx_reverb_mapping",
            ptr_ok == ptr_total,
            f"FX reverb line pointers matched and mapped: {ptr_ok}/{ptr_total}",
        )
    )
    return results


def verify_ringdma(consts: dict[str, int | list[int]], pno1_sram: bytes) -> list[CheckResult]:
    chains = consts["CHAINS"]
    dma_base = consts["DMA_BASE"]
    assert isinstance(chains, list) and isinstance(dma_base, int)
    expected = [
        (1, dma_base | 0x09_6634, dma_base | 0x0E_31A6, 0x40),
        (1, dma_base | 0x09_67FE, dma_base | 0x0E_359E, 0x40),
    ]
    matched = 0
    for head, exp in zip(chains, expected, strict=True):
        if head * 4 + 16 > len(pno1_sram):
            continue
        rec = struct.unpack_from("<4I", pno1_sram, head * 4)
        if rec == exp:
            matched += 1
    return [
        CheckResult(
            "ringdma.pno_chain_heads",
            len(chains) == 2 and matched == 2,
            f"PNO Core1 ringdma chain heads matched: {matched}/{len(chains)}",
        )
    ]


def verify_fir_accel(consts: dict[str, int], pno1_sram: bytes) -> list[CheckResult]:
    dma_base = consts["DMA_BASE"]
    tag_mask = consts["DMA_TAG_MASK"]
    word_mask = consts["DMA_WORD_MASK"]
    tcb_words = consts["TCB_WORDS"]

    if tcb_words != 13:
        return [
            CheckResult(
                "fir_accel.tcb_words",
                False,
                f"expected 13-word FIR TCB, got {tcb_words}",
            )
        ]

    # Verify the 4-TCB circular chain in PNO Core 1 SRAM.
    ptr_indices = (0, 3, 4, 7, 8, 11)  # CP, CI, OB, OI, IB, II
    expected_next = (
        FIR_TCB_TOPS[1],
        FIR_TCB_TOPS[2],
        FIR_TCB_TOPS[3],
        FIR_TCB_TOPS[0],
    )
    ok_tcbs = 0
    for top, nxt_top in zip(FIR_TCB_TOPS, expected_next, strict=True):
        base = top - (tcb_words - 1)
        if base < 0 or (top + 1) * 4 > len(pno1_sram):
            continue
        w = struct.unpack_from(f"<{tcb_words}I", pno1_sram, base * 4)
        tags_ok = all((w[i] & tag_mask) == dma_base for i in ptr_indices)
        next_ok = (w[0] & word_mask) == nxt_top
        shape_ok = (
            w[1] == 0x172
            and w[2] == 1
            and w[5] == 0x40
            and w[6] == 2
            and w[9] == 0x32A
            and w[10] == 2
            and w[12] == 0x3C171
        )
        if tags_ok and next_ok and shape_ok:
            ok_tcbs += 1
    return [
        CheckResult(
            "fir_accel.pno_tcb_chain",
            ok_tcbs == len(FIR_TCB_TOPS),
            f"PNO Core1 FIR0 circular 13-word TCBs verified: {ok_tcbs}/{len(FIR_TCB_TOPS)}",
        )
    ]


def verify_epchain(consts: dict[str, int], bank0: bytes) -> list[CheckResult]:
    addr_mask = consts["ADDR_MASK"]
    tcb_alias = consts["TCB_ALIAS"]
    if EPCHAIN_INIT_OFFSET + 12 + EPCHAIN_INIT_WORDS * 4 > len(bank0):
        return [CheckResult("epchain.init_record", False, "bank0_CODE too short for init record")]

    rec_type, nwords, dm_base = struct.unpack_from("<3I", bank0, EPCHAIN_INIT_OFFSET)
    if rec_type != EPCHAIN_INIT_TYPE or nwords != EPCHAIN_INIT_WORDS or dm_base != EPCHAIN_DM_BASE:
        return [
            CheckResult(
                "epchain.init_record",
                False,
                f"unexpected header type={rec_type} nwords={nwords} dm_base=0x{dm_base:x}",
            )
        ]

    words = struct.unpack_from(f"<{nwords}I", bank0, EPCHAIN_INIT_OFFSET + 12)
    s0_ok = s1_ok = s2_zero = 0
    for s in range(EPCHAIN_SLOTS):
        i0 = s * EPCHAIN_TCBS_PER_SLOT
        i1 = i0 + 1
        i2 = i0 + 2
        cp0 = words[i0 * EPCHAIN_TCB_WORDS]
        cp1 = words[i1 * EPCHAIN_TCB_WORDS]
        cp2 = words[i2 * EPCHAIN_TCB_WORDS]
        exp_iop_1 = (dm_base + i1 * EPCHAIN_TCB_WORDS + 5) - tcb_alias
        exp_iop_2 = (dm_base + i2 * EPCHAIN_TCB_WORDS + 5) - tcb_alias
        if (cp0 & addr_mask) == exp_iop_1:
            s0_ok += 1
        if (cp1 & addr_mask) == exp_iop_2:
            s1_ok += 1
        if cp2 == 0:
            s2_zero += 1
    all_ok = s0_ok == EPCHAIN_SLOTS and s1_ok == EPCHAIN_SLOTS and s2_zero == EPCHAIN_SLOTS
    return [
        CheckResult(
            "epchain.tcb_alias_chain",
            all_ok,
            f"bank0_CODE 68x3 TCBs: s0->s1={s0_ok}/{EPCHAIN_SLOTS} "
            f"s1->s2={s1_ok}/{EPCHAIN_SLOTS} s2==0={s2_zero}/{EPCHAIN_SLOTS}",
        )
    ]


def verify_pcm_feed(consts: dict[str, int], boot_log_path: Path) -> list[CheckResult]:
    zone_block = consts["ZONE_BLOCK"]
    zone_stride = consts["ZONE_STRIDE"]
    unity_word = consts["UNITY_WORD"]

    sy_writes: dict[int, int] = {}
    with boot_log_path.open(encoding="utf-8") as fh:
        for line in fh:
            rec = json.loads(line)
            if rec.get("chip") == "SY":
                sy_writes[int(rec["dm"], 16)] = int(rec["w2"], 16)

    matched = 0
    total = SY_VOICE_PAIRS * 2
    for pair in range(SY_VOICE_PAIRS):
        for off in (8, 9):
            addr = zone_block + zone_stride * pair + off
            if sy_writes.get(addr) == unity_word:
                matched += 1
    return [
        CheckResult(
            "pcm_feed.sy_zone_boot_init",
            matched == total,
            f"SY boot_log zone unity writes matched: {matched}/{total}",
        )
    ]


def verify_preset_entries(
    entries: dict[str, int],
    ldr_images: dict[str, bytes],
) -> list[CheckResult]:
    def section_entries(img_name: str) -> list[int]:
        blocks, _ = ns4_dsp_ldr.parse_blocks(ldr_images[img_name])
        return [b.address for b in blocks if b.kind == ns4_dsp_ldr.SECTION]

    fx_sec = section_entries("FX")
    pno_sec = section_entries("PNO")
    org_sec = section_entries("ORG")

    checks = [
        ("preset.FX1_entry", fx_sec[0] == entries["FX1"], fx_sec[0], entries["FX1"]),
        ("preset.FX2_entry", fx_sec[1] == entries["FX2"], fx_sec[1], entries["FX2"]),
        (
            "preset.pno_entry",
            pno_sec[0] == entries["pno_preset"],
            pno_sec[0],
            entries["pno_preset"],
        ),
        (
            "preset.pno_core2_entry",
            pno_sec[1] == entries["org_preset"],
            pno_sec[1],
            entries["org_preset"],
        ),
        (
            "preset.org1_entry",
            org_sec[0] == entries["org1_preset"],
            org_sec[0],
            entries["org1_preset"],
        ),
        (
            "preset.org_entry",
            org_sec[1] == entries["org_preset"],
            org_sec[1],
            entries["org_preset"],
        ),
    ]
    return [
        CheckResult(name, ok, f"LDR=0x{got:06x} rs=0x{exp:06x}") for name, ok, got, exp in checks
    ]


def run_all(
    lle_dir: Path,
    bank0_path: Path,
    boot_log_path: Path,
    sharc_src: Path = SHARC_SRC,
) -> list[CheckResult]:
    sdram_c = parse_sdram_consts((sharc_src / "core" / "sdram.rs").read_text(encoding="utf-8"))
    ringdma_c = parse_ringdma_consts(
        (sharc_src / "core" / "periph" / "ringdma.rs").read_text(encoding="utf-8")
    )
    fir_c = parse_fir_accel_consts(
        (sharc_src / "core" / "periph" / "fir_accel.rs").read_text(encoding="utf-8")
    )
    epchain_c = parse_epchain_consts(
        (sharc_src / "core" / "periph" / "epchain.rs").read_text(encoding="utf-8")
    )
    pcm_c = parse_pcm_feed_consts(
        (sharc_src / "runner" / "pcm_feed.rs").read_text(encoding="utf-8")
    )
    entries = parse_preset_entries(
        (sharc_src / "runner" / "live_presets.rs").read_text(encoding="utf-8"),
        (sharc_src / "runner" / "fx_run.rs").read_text(encoding="utf-8"),
    )

    ldr_images = {
        "FX": (lle_dir / "img" / "dsp_image_0_FX.bin").read_bytes(),
        "PNO": (lle_dir / "img" / "dsp_image_1_PNO.bin").read_bytes(),
        "ORG": (lle_dir / "img" / "dsp_image_2_ORG.bin").read_bytes(),
    }
    fx_srams = {
        1: (lle_dir / "FX" / "core1_sram.bin").read_bytes(),
        2: (lle_dir / "FX" / "core2_sram.bin").read_bytes(),
    }
    pno1_sram = (lle_dir / "PNO" / "core1_sram.bin").read_bytes()
    bank0 = bank0_path.read_bytes()

    results: list[CheckResult] = []
    results.extend(verify_sdram(sdram_c, ldr_images, fx_srams))
    results.extend(verify_ringdma(ringdma_c, pno1_sram))
    results.extend(verify_fir_accel(fir_c, pno1_sram))
    results.extend(verify_epchain(epchain_c, bank0))
    results.extend(verify_pcm_feed(pcm_c, boot_log_path))
    results.extend(verify_preset_entries(entries, ldr_images))
    return results


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lle-dir", type=Path, default=None, help="Override LLE dump directory")
    parser.add_argument("--bank0", type=Path, default=None, help="Override bank0_CODE.bin path")
    parser.add_argument("--boot-log", type=Path, default=None, help="Override boot_log.jsonl path")
    args = parser.parse_args(argv)

    explicit = any(x is not None for x in (args.lle_dir, args.bank0, args.boot_log))
    lle_dir = args.lle_dir or DEFAULT_LLE_DIR
    bank0 = args.bank0 or (lle_dir / "arm" / "bank0_CODE.bin")
    boot_log = args.boot_log or (lle_dir / "boot_log.jsonl")

    required = [
        lle_dir / "img" / "dsp_image_0_FX.bin",
        lle_dir / "img" / "dsp_image_1_PNO.bin",
        lle_dir / "img" / "dsp_image_2_ORG.bin",
        lle_dir / "FX" / "core1_sram.bin",
        lle_dir / "FX" / "core2_sram.bin",
        lle_dir / "PNO" / "core1_sram.bin",
        bank0,
        boot_log,
    ]
    missing = [p for p in required if not p.is_file()]
    if missing:
        if explicit:
            for p in missing:
                print(f"ERROR: missing explicit path: {p}", file=sys.stderr)
            return 2
        print(f"SKIP: local firmware images absent ({len(missing)} missing, e.g. {missing[0]})")
        return 0

    results = run_all(lle_dir, bank0, boot_log)
    failed = 0
    for r in results:
        status = "PASS" if r.ok else "FAIL"
        print(f"[{status}] {r.name}: {r.detail}")
        if not r.ok:
            failed += 1
    print(f"Summary: {len(results) - failed}/{len(results)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
