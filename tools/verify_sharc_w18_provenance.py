#!/usr/bin/env python3
"""Wave 18 provenance verifier for `crates/nord-sharc` (Pt3).

Parses constants directly from the Rust source files (no duplicated constant
literals) and verifies them against the local v1.66 LLE firmware images and L2
descriptor dumps:

- `crates/nord-sharc/src/core/periph/iir_accel.rs` vs `img/dsp_image_4_SMP.bin`
- `crates/nord-sharc/src/runner/fx_run.rs` vs `FX/core1_sram.bin`, `FX/core2_sram.bin`
- `crates/nord-sharc/src/core/periph/sport.rs` vs `FX/core1_l2.bin`, `PNO/core1_l2.bin`,
  `ORG/core1_l2.bin`
- `crates/nord-sharc/src/runner/audio_bus_node.rs` vs `FX/core1_l2.bin`
- `crates/nord-sharc/src/core/periph/sec.rs` vs `FX/core1_sram.bin`, `PNO/core1_sram.bin`,
  `ORG/core1_sram.bin` (read-only cross-check; CCES datasheet tags stay EMPIRICAL)

No firmware bytes or disassembly are printed or stored (D20/D128).
When the default `--lle-dir` is absent, prints `SKIP` and exits 0.
When an explicit `--lle-dir` is missing, exits non-zero.
"""

from __future__ import annotations

import argparse
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DEFAULT_LLE_DIR = Path(r"C:\dev\nord-stage-4-emulator\.reference\lle166")

IIR_ACCEL_RS = Path("crates/nord-sharc/src/core/periph/iir_accel.rs")
FX_RUN_RS = Path("crates/nord-sharc/src/runner/fx_run.rs")
SPORT_RS = Path("crates/nord-sharc/src/core/periph/sport.rs")
AUDIO_BUS_NODE_RS = Path("crates/nord-sharc/src/runner/audio_bus_node.rs")
SEC_RS = Path("crates/nord-sharc/src/core/periph/sec.rs")

# Fixed firmware offsets (v1.66) where structures live; verified constants come from `.rs`.
SMP_TCB0_FILE_OFFSET = 0x05878
SMP_TCB_COUNT = 8
SMP_TCB0_BASE_DM = 0xB2313
FX_SPORT3B_DESC_VA = 0x20004260
FX_SPORT3B_DESC_COUNT = 8
FX_SPORT2D_RX_VAS = (0x200040C8, 0x200040E4, 0x20004100, 0x2000411C, 0x20004138, 0x20004154)
PNO_SPORT2D_TX_VAS = (0x200040C8, 0x200040E4)
ORG_SPORT2D_TX_VAS = (0x200040A0, 0x200040BC)
L2_BASE_VA = 0x20000000
CODE_REGION_START = 0x240000
CODE_REGION_END = 0x260000
FX_PC_BASE = 0x120000


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def _parse_int_lit(raw: str) -> int:
    return int(raw.replace("_", ""), 0)


def parse_const_u32(source: str, name: str) -> int:
    """Parse `(pub | pub(crate) )?const <name>: u32 = <int>;` from Rust source."""
    m = re.search(
        rf"(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*u32\s*=\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*;",
        source,
    )
    if not m:
        raise ValueError(f"missing u32 constant {name}")
    return _parse_int_lit(m.group(1))


def parse_range_u32(source: str, name: str) -> tuple[int, int]:
    """Parse `pub const <name>: Range<u32> = <start>..<end>;`."""
    m = re.search(
        rf"(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*Range<u32>\s*=\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*\.\.\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*;",
        source,
    )
    if not m:
        raise ValueError(f"missing Range<u32> constant {name}")
    return _parse_int_lit(m.group(1)), _parse_int_lit(m.group(2))


def parse_u32_pair(source: str, name: str) -> tuple[int, int]:
    """Parse `pub const <name>: [u32; 2] = [<a>, <b>];`."""
    m = re.search(
        rf"(?:pub(?:\([^)]*\))?\s+)?const\s+{re.escape(name)}\s*:\s*\[u32;\s*2\]\s*=\s*\[\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*,\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*\]\s*;",
        source,
    )
    if not m:
        raise ValueError(f"missing [u32; 2] constant {name}")
    return _parse_int_lit(m.group(1)), _parse_int_lit(m.group(2))


def parse_fx_core(source: str, name: str) -> dict[str, int]:
    """Parse key u32 address fields from `pub const FX1/FX2: FxCore = FxCore { ... };`."""
    m = re.search(
        rf"pub\s+const\s+{re.escape(name)}\s*:\s*FxCore\s*=\s*FxCore\s*\{{(.*?)\}};",
        source,
        re.DOTALL,
    )
    if not m:
        raise ValueError(f"missing FxCore constant {name}")
    body = m.group(1)
    out: dict[str, int] = {}
    for field in ("entry", "idle_pc", "trigger", "ping_select", "input_base"):
        fm = re.search(rf"\b{field}\s*:\s*(0x[0-9a-fA-F_]+|\d[\d_]*)", body)
        if not fm:
            raise ValueError(f"missing field {field} in {name}")
        out[field] = _parse_int_lit(fm.group(1))
    om = re.search(
        r"\bout\s*:\s*OutLoc::(?:Fixed|Pointer)\(\s*(0x[0-9a-fA-F_]+|\d[\d_]*)\s*\)", body
    )
    if not om:
        raise ValueError(f"missing out field in {name}")
    out["out"] = _parse_int_lit(om.group(1))
    return out


def _find_visa_hl(code: bytes, val: int) -> int | None:
    """Find a 32-bit immediate encoded as (hi_u16, lo_u16) little-endian parcels."""
    pat = struct.pack("<HH", (val >> 16) & 0xFFFF, val & 0xFFFF)
    idx = code.find(pat)
    return None if idx == -1 else CODE_REGION_START + idx


def _find_visa_lh(code: bytes, val: int) -> int | None:
    """Find a 32-bit immediate encoded as (lo_u16, hi_u16) little-endian parcels."""
    pat = struct.pack("<HH", val & 0xFFFF, (val >> 16) & 0xFFFF)
    idx = code.find(pat)
    return None if idx == -1 else CODE_REGION_START + idx


def _has_u32_in_code(code: bytes, val: int) -> int | None:
    return _find_visa_hl(code, val) or _find_visa_lh(code, val)


def verify_iir_accel(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    src = (repo_root / IIR_ACCEL_RS).read_text(encoding="utf-8")
    tcb_words = parse_const_u32(src, "TCB_WORDS")
    section_words = parse_const_u32(src, "SECTION_WORDS")
    max_biquads = parse_const_u32(src, "MAX_BIQUADS")
    dma_base = parse_const_u32(src, "DMA_BASE")
    dma_mask = parse_const_u32(src, "DMA_MASK")

    smp = (lle_dir / "img" / "dsp_image_4_SMP.bin").read_bytes()
    results: list[CheckResult] = []
    stride_bytes = tcb_words * 4
    expected_ciiir_stride = max_biquads * section_words
    prev_ciiir: int | None = None
    all_ok = True
    bad_detail = ""
    for ch in range(SMP_TCB_COUNT):
        off = SMP_TCB0_FILE_OFFSET + ch * stride_bytes
        if off + 13 * 4 > len(smp):
            all_ok = False
            bad_detail = f"ch {ch} offset 0x{off:x} out of range"
            break
        words = struct.unpack_from("<13I", smp, off)
        (
            nxt,
            _cciir,
            _cmiir,
            ciiir,
            _obiir,
            _ociir,
            _omiir,
            _oiiir,
            _ibiir,
            _iciir,
            _imiir,
            _iiiir,
            ctl2,
        ) = words
        expected_top = SMP_TCB0_BASE_DM + ((ch + 1) % SMP_TCB_COUNT) * tcb_words + (tcb_words - 1)
        if nxt != expected_top:
            all_ok = False
            bad_detail = f"ch {ch} next=0x{nxt:x} != expected top 0x{expected_top:x}"
            break
        if prev_ciiir is not None and ciiir - prev_ciiir != expected_ciiir_stride:
            all_ok = False
            bad_detail = (
                f"ch {ch} ciiir stride {ciiir - prev_ciiir} != "
                f"MAX_BIQUADS*SECTION_WORDS ({expected_ciiir_stride})"
            )
            break
        prev_ciiir = ciiir
        if (ctl2 & 0xF) + 1 != max_biquads:
            all_ok = False
            bad_detail = f"ch {ch} ctl2 biquads {(ctl2 & 0xF) + 1} != MAX_BIQUADS ({max_biquads})"
            break
        if (SMP_TCB0_BASE_DM & ~dma_mask) != dma_base:
            all_ok = False
            bad_detail = f"base 0x{SMP_TCB0_BASE_DM:x} masked with 0x{dma_mask:x} != 0x{dma_base:x}"
            break
    detail = (
        f"dsp_image_4_SMP.bin @0x{SMP_TCB0_FILE_OFFSET:x}: {SMP_TCB_COUNT} TCBs, "
        f"stride={tcb_words}, ciiir_step={expected_ciiir_stride}, biquads={max_biquads}"
        if all_ok
        else bad_detail
    )
    results.append(CheckResult("iir_accel.smp_tcb_ring", all_ok, detail))
    return results


def verify_fx_run(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    src = (repo_root / FX_RUN_RS).read_text(encoding="utf-8")
    fx1 = parse_fx_core(src, "FX1")
    fx2 = parse_fx_core(src, "FX2")
    ping_value = parse_const_u32(src, "PING_VALUE")
    peer_counter = parse_const_u32(src, "PEER_COUNTER")
    self_counter = parse_const_u32(src, "SELF_COUNTER")

    results: list[CheckResult] = []
    for label, sram_name, cfg, extra in (
        ("FX1", "FX/core1_sram.bin", fx1, {}),
        (
            "FX2",
            "FX/core2_sram.bin",
            fx2,
            {"PEER_COUNTER": peer_counter, "SELF_COUNTER": self_counter},
        ),
    ):
        d = (lle_dir / sram_name).read_bytes()
        code = d[CODE_REGION_START:CODE_REGION_END]
        expected_trig_off = CODE_REGION_START + 2 * (cfg["idle_pc"] - FX_PC_BASE) + 4
        trig_off = _find_visa_hl(code, cfg["trigger"])
        results.append(
            CheckResult(
                f"fx_run.{label}.trigger_at_idle_pc",
                trig_off == expected_trig_off,
                (
                    f"trigger=0x{cfg['trigger']:x}"
                    f" found={hex(trig_off) if trig_off else None}"
                    f" expected={hex(expected_trig_off)}"
                ),
            )
        )
        ping_off = _find_visa_hl(code, cfg["ping_select"])
        pval_off = _find_visa_hl(code, ping_value)
        results.append(
            CheckResult(
                f"fx_run.{label}.ping_select_and_value",
                ping_off is not None and pval_off is not None and pval_off == ping_off + 6,
                (
                    f"ping_select={hex(ping_off) if ping_off else None},"
                    f" PING_VALUE={hex(pval_off) if pval_off else None}"
                ),
            )
        )
        for field in ("input_base", "out"):
            off = _find_visa_hl(code, cfg[field])
            results.append(
                CheckResult(
                    f"fx_run.{label}.{field}",
                    off is not None,
                    f"{field}=0x{cfg[field]:x} at {hex(off) if off else None}",
                )
            )
        for ename, eval_ in extra.items():
            off = _find_visa_hl(code, eval_)
            results.append(
                CheckResult(
                    f"fx_run.{label}.{ename}",
                    off is not None,
                    f"{ename}=0x{eval_:x} at {hex(off) if off else None}",
                )
            )
    return results


def verify_sport(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    src = (repo_root / SPORT_RS).read_text(encoding="utf-8")
    g_start, g_end = parse_range_u32(src, "GLOBAL")
    cb0, cb1 = parse_u32_pair(src, "CORE_BASE")
    win_words = parse_const_u32(src, "WINDOW_WORDS")

    results: list[CheckResult] = []
    # Internal consistency: CORE_BASE[0] << 2 == GLOBAL.start, stride == WINDOW_WORDS
    step_bytes = win_words * 4
    geom_ok = (cb0 << 2) == g_start and (cb1 - cb0) == win_words and g_end > (cb1 << 2)
    results.append(
        CheckResult(
            "sport.global_geometry",
            geom_ok,
            (
                f"GLOBAL=0x{g_start:x}..0x{g_end:x}"
                f" CORE_BASE=[0x{cb0:x},0x{cb1:x}] WINDOW_WORDS=0x{win_words:x}"
            ),
        )
    )

    l2_fx = (lle_dir / "FX" / "core1_l2.bin").read_bytes()
    bad_fx: list[str] = []
    for va in FX_SPORT2D_RX_VAS:
        off = va - L2_BASE_VA
        _nxt, addr, cfg, x, xmod, y, ymod_u = struct.unpack_from("<7I", l2_fx, off)
        if (
            not (g_start <= addr < g_end)
            or x != 2
            or xmod != step_bytes
            or y != 40
            or cfg != 0x04064223
        ):
            bad_fx.append(f"@0x{va:x}(addr=0x{addr:x},xmod=0x{xmod:x})")
    results.append(
        CheckResult(
            "sport.fx_2d_rx_xmod",
            not bad_fx,
            f"{len(FX_SPORT2D_RX_VAS)} FX 2D RX descriptors match xmod=0x{step_bytes:x}"
            if not bad_fx
            else f"mismatch: {', '.join(bad_fx)}",
        )
    )

    for label, rel, vas in (
        ("pno", "PNO/core1_l2.bin", PNO_SPORT2D_TX_VAS),
        ("org", "ORG/core1_l2.bin", ORG_SPORT2D_TX_VAS),
    ):
        l2 = (lle_dir / rel).read_bytes()
        ok = True
        for va in vas:
            _nxt, addr, cfg, x, xmod, y, _ymod = struct.unpack_from("<7I", l2, va - L2_BASE_VA)
            if (
                not (g_start <= addr < g_end)
                or cfg != 0x04A64225
                or x != 2
                or y != 40
                or xmod != 0xA0
            ):
                ok = False
                break
        results.append(
            CheckResult(
                f"sport.{label}_2d_tx_window",
                ok,
                (
                    f"{len(vas)} {label.upper()} 2D TX descriptors"
                    f" inside GLOBAL 0x{g_start:x}..0x{g_end:x}"
                ),
            )
        )
    return results


def verify_audio_bus_node(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    src = (repo_root / AUDIO_BUS_NODE_RS).read_text(encoding="utf-8")
    rx_base = parse_const_u32(src, "FX1_SMP_RECEIVE_BASE")
    sport_src = (repo_root / SPORT_RS).read_text(encoding="utf-8")
    g_start, _ = parse_range_u32(sport_src, "GLOBAL")
    cb0, cb1 = parse_u32_pair(sport_src, "CORE_BASE")
    step_bytes = (cb1 - cb0) * 4

    l2_fx = (lle_dir / "FX" / "core1_l2.bin").read_bytes()
    expected_addrs = [
        g_start + rx_base * 4,
        g_start + step_bytes + rx_base * 4,
        g_start + (rx_base + 10) * 4,
        g_start + step_bytes + (rx_base + 10) * 4,
    ]
    bad: list[str] = []
    for i in range(FX_SPORT3B_DESC_COUNT):
        va = FX_SPORT3B_DESC_VA + i * 20
        nxt, addr, cfg, xcnt, xmod = struct.unpack_from("<5I", l2_fx, va - L2_BASE_VA)
        want_next = FX_SPORT3B_DESC_VA + ((i + 1) % FX_SPORT3B_DESC_COUNT) * 20
        if nxt != want_next or cfg != 0x00044223 or xcnt != 10 or xmod != 4:
            bad.append(f"[{i}] hdr mismatch")
        if i < 4 and addr != expected_addrs[i]:
            bad.append(f"[{i}] addr=0x{addr:x} != 0x{expected_addrs[i]:x}")
    return [
        CheckResult(
            "audio_bus_node.fx1_smp_receive_ring",
            not bad,
            (
                f"SPORT3B ring @0x{FX_SPORT3B_DESC_VA:x}: 8x10-word transfers,"
                f" base DM(0x{rx_base:x})/+10"
            )
            if not bad
            else "; ".join(bad),
        )
    ]


def verify_sec(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    src = (repo_root / SEC_RS).read_text(encoding="utf-8")
    base = parse_const_u32(src, "BASE")
    end_off = parse_const_u32(src, "END")
    csid1_off = parse_const_u32(src, "CSID1")
    sctl0_off = parse_const_u32(src, "SCTL0")

    csid1_va = base + csid1_off
    end_va = base + end_off
    sctl94_va = base + sctl0_off + 8 * 94
    sctl90_va = base + sctl0_off + 8 * 90

    results: list[CheckResult] = []
    for chip, sctl_va in (("FX", sctl94_va), ("PNO", sctl94_va), ("ORG", sctl90_va)):
        d = (lle_dir / chip / "core1_sram.bin").read_bytes()
        code = d[CODE_REGION_START:CODE_REGION_END]
        hits = {
            "CSID1": _has_u32_in_code(code, csid1_va),
            "END": _has_u32_in_code(code, end_va),
            "SCTL": _has_u32_in_code(code, sctl_va),
        }
        ok = all(v is not None for v in hits.values())
        detail = ", ".join(f"{k}={hex(v) if v else None}" for k, v in hits.items())
        results.append(CheckResult(f"sec.{chip.lower()}_core1_refs", ok, detail))
    return results


def run_all(repo_root: Path, lle_dir: Path) -> list[CheckResult]:
    results: list[CheckResult] = []
    results.extend(verify_iir_accel(repo_root, lle_dir))
    results.extend(verify_fx_run(repo_root, lle_dir))
    results.extend(verify_sport(repo_root, lle_dir))
    results.extend(verify_audio_bus_node(repo_root, lle_dir))
    results.extend(verify_sec(repo_root, lle_dir))
    return results


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    ap.add_argument(
        "--repo-root", type=Path, default=REPO, help="Repository root containing crates/"
    )
    ap.add_argument(
        "--lle-dir", type=Path, default=None, help="Path to unpacked v1.66 lle166 directory"
    )
    args = ap.parse_args(argv)

    explicit = args.lle_dir is not None
    lle_dir = args.lle_dir if explicit else DEFAULT_LLE_DIR
    if not lle_dir.is_dir():
        if explicit:
            print(f"FAIL: explicit --lle-dir not found: {lle_dir}", file=sys.stderr)
            return 1
        print(f"SKIP: default LLE directory absent ({lle_dir})")
        return 0

    results = run_all(args.repo_root, lle_dir)
    failed = [r for r in results if not r.ok]
    for r in results:
        status = "PASS" if r.ok else "FAIL"
        print(f"[{status}] {r.name}: {r.detail}")
    print(f"Summary: {len(results) - len(failed)}/{len(results)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
