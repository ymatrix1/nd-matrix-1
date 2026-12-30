#!/usr/bin/env python3
"""Check OS v1.66 ARM reads of ``\\0sty`` bytes ``+3``, ``+7``, ``+95``, and ``+98``.

Uses the same sample loader (``arm_sample_probe``) and apply routine (``sty_apply_map``) to test
whether ``0xC01C1ACC(layer + 0x238, object + 0xFC)``, ``bind_layer``, or the eight senders in
``sty_send_map.SENDERS`` read ``+3`` (``AMP_VELOCITY``, ``object + 0x160``), ``+7``
(``VIBRATO_RATE``, ``object + 0x170``), or the 108-byte extension fields ``+94/+95/+98``.

Only derived numbers and boolean flags are written to CSV (D20/D128).

    uv run --with unicorn --with capstone python tools/arm_sty_remaining.py \\
        target/fw_unpacked/bank0_CODE.bin target/fw_unpacked/bank0_SRAM.bin \\
        --cache target/settled.snap --ns4b FACTORY.ns4b \\
        --csv docs/research/data/sty-remaining-check.csv
"""

from __future__ import annotations

import argparse
import struct
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import sty_apply_map as am

SAMPLE_92 = "Samp Lib/Accordion_Harm/Carina Accordion 1_PS 4.1.nsmp4"
SAMPLE_108 = "Samp Lib/Strings Ensemble/Spitfire String Quintet 4.2.nsmp4"

# VERIFIED (sty_parse_map.py, this tool): struct offsets inside `object + 0xFC`.
STRUCT_AMP_VEL = 0x64  # sty +3, object +0x160
STRUCT_VIB_RATE = 0x74  # sty +7, object +0x170
STRUCT_REL_0 = 0x128  # sty +79 (overwritten by +98 when +94 != 0 and +95 == 1)
STRUCT_EXT_FLAG = 0x155  # byte 1 of word 0x154, object +0x251 (sty +94 != 0 && +95 == 1)
STRUCT_EXT_REL_0 = 0x170  # sty +98, object +0x26C (copy of +98..+104 when +94 != 0)

EXT_PRESENCE, EXT_FLAG = 94, 95
BLOCK_REL_0 = 0x1F4  # (release_0 - 64) << 24 in layer + 0x238
BLOCK_EXT_ENABLE = 0x224
BLOCK_EXT_CURVE = (0x22C, 0x234, 0x23C, 0x244, 0x24C, 0x254)
NO_DROP_WORD = 0xC0000000

CSV_HEADER = (
    "kind,sample_len,sty_byte,struct_offset,object_offset,read_by_apply,"
    "read_by_bind_or_senders,apply_diffs,note"
)


@dataclass(frozen=True)
class FieldResult:
    """Derived observation for one probed field or gating case."""

    kind: str
    sample_len: int
    sty_byte: str
    struct_offset: int
    object_offset: int
    read_by_apply: int
    read_by_bind_or_senders: int
    apply_diffs: int
    note: str

    def to_csv(self) -> str:
        return (
            f"{self.kind},{self.sample_len},{self.sty_byte},{self.struct_offset:#x},"
            f"{self.object_offset:#x},{self.read_by_apply},{self.read_by_bind_or_senders},"
            f"{self.apply_diffs},{self.note}"
        )


def diff_words(before: dict[int, int], after: dict[int, int]) -> dict[int, tuple[int, int]]:
    """Return `{offset: (old, new)}` for every written word that changed (missing: -1)."""
    return {
        k: (before.get(k, -1), after.get(k, -1))
        for k in sorted(set(before) | set(after))
        if before.get(k) != after.get(k)
    }


def ext_gate_active(b94: int, b95: int) -> bool:
    """Firmware parser rule: 108-byte extension is active iff ``+94 != 0`` and ``+95 == 1``."""
    return b94 != 0 and b95 == 1


def expected_rel0_word(value: int) -> int:
    """Encoding written by `0xC01C1ACC` to `block + 0x1F4`."""
    return ((value - 64) << 24) & 0xFFFFFFFF


def probe_sample(
    code: Path,
    sram: Path,
    cache: Path,
    data: bytes,
    sample_len: int,
    extra_probes: list[tuple[str, int, dict[int, int | bytes]]],
) -> tuple[list[FieldResult], dict[int, int], set[int]]:  # pragma: no cover - needs local firmware
    """Load `data`, trace reads of `object + 0xFC` in `0xC01C1ACC`, and probe field changes."""
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_sample_probe as sp
    import sty_send_map as sm
    import unicorn

    rig = kd.build_rig(code, sram, cache)
    emu = rig.emu
    sp.serve_sample(emu, sp.sample_device_image(data, "probe"))
    objects: list[int] = []
    emu.uc.hook_add(
        unicorn.UC_HOOK_CODE,
        lambda *_: objects.append(emu.reg(0) - am.STRUCT),
        begin=0xC01D2988,
        end=0xC01D2988,
    )
    if sp.load_sample(emu) != 0:
        raise SystemExit("loader failed")
    obj = objects[0]
    parsed = obj + am.STRUCT
    base = bytes(emu.uc.mem_read(parsed, am.STRUCT_LEN))

    bind_hits: set[int] = set()

    def on_obj_read(_uc, _a, addr, _sz, _v, _d) -> None:  # noqa: ANN001
        bind_hits.add(addr - parsed)

    h_bind = emu.uc.hook_add(
        unicorn.UC_HOOK_MEM_READ, on_obj_read, begin=parsed, end=parsed + am.STRUCT_LEN - 1
    )
    sp.bind_layer(emu, 0)
    lay = emu.read32(sp.SYNTH_LAYER_TABLE)
    layer = bytes(emu.uc.mem_read(lay, 0x1000))
    block = lay + am.BLOCK
    for sender in sm.SENDERS:
        ec.ast.call_preserving(emu, sender, block, max_insns=5_000_000)
    emu.uc.hook_del(h_bind)

    apply_reads: set[int] = set()
    written: dict[int, int] = {}

    def on_apply_read(_uc, _a, addr, _sz, _v, _d) -> None:  # noqa: ANN001
        apply_reads.add(addr - parsed)

    def on_write(_uc, _a, addr, _sz, val, _d) -> None:  # noqa: ANN001
        if addr >= block:
            written[addr - block] = val & 0xFFFFFFFF

    emu.uc.hook_add(
        unicorn.UC_HOOK_MEM_READ, on_apply_read, begin=parsed, end=parsed + am.STRUCT_LEN - 1
    )
    emu.uc.hook_add(unicorn.UC_HOOK_MEM_WRITE, on_write, begin=lay, end=lay + 0xFFF)

    def run(patch: dict[int, int | bytes] | None = None) -> dict[int, int]:
        emu.uc.mem_write(lay, layer)
        emu.uc.mem_write(parsed, base)
        if patch:
            for off, val in patch.items():
                raw_val = val if isinstance(val, bytes) else struct.pack("<I", val)
                emu.uc.mem_write(parsed + off, raw_val)
        written.clear()
        ec.ast.call_preserving(emu, am.APPLY, block, parsed, max_insns=5_000_000)
        return dict(written)

    apply_reads.clear()
    base_w = run()

    results: list[FieldResult] = []
    for label, struct_off, patch in extra_probes:
        after_w = run(patch)
        diffs = diff_words(base_w, after_w)
        note = "unchanged"
        if diffs:
            if BLOCK_REL_0 in diffs:
                note = f"block+0x1f4={diffs[BLOCK_REL_0][0]:#x}->{diffs[BLOCK_REL_0][1]:#x}"
            elif BLOCK_EXT_ENABLE in diffs:
                note = f"ext_enable_cleared_curves_to_{NO_DROP_WORD:#x}"
            else:
                note = f"first_diff={next(iter(diffs)):#x}"
        results.append(
            FieldResult(
                kind="apply_probe",
                sample_len=sample_len,
                sty_byte=label,
                struct_offset=struct_off,
                object_offset=am.STRUCT + struct_off,
                read_by_apply=int(struct_off in apply_reads),
                read_by_bind_or_senders=int(struct_off in bind_hits),
                apply_diffs=len(diffs),
                note=note,
            )
        )
    return results, base_w, apply_reads


def probe_ext_gates(
    code: Path, sram: Path, cache: Path, data: bytes
) -> list[FieldResult]:  # pragma: no cover - needs local firmware
    """Test parser gating and apply behaviour of ``(+94, +95)`` on a 108-byte sample."""
    import arm_edit_capture as ec
    import arm_keydown as kd
    import arm_sample_probe as sp
    import sty_send_map as sm
    import unicorn

    sty = next(c for c in sp.chunks(data) if c.tag == "sty")
    raw = data[sty.start : sty.start + sty.length]
    rel79 = raw[79]
    rel98 = raw[98]
    base_written: dict[int, int] | None = None
    rows: list[FieldResult] = []
    for b94, b95 in ((1, 1), (1, 0), (1, 2), (1, 255), (0, 1)):
        buf = bytearray(data)
        buf[sty.start + EXT_PRESENCE] = b94
        buf[sty.start + EXT_FLAG] = b95
        rig = kd.build_rig(code, sram, cache)
        emu = rig.emu
        sp.serve_sample(emu, sp.sample_device_image(bytes(buf), "probe"))
        objects: list[int] = []
        emu.uc.hook_add(
            unicorn.UC_HOOK_CODE,
            lambda *_: objects.append(emu.reg(0) - am.STRUCT),
            begin=0xC01D2988,
            end=0xC01D2988,
        )
        if sp.load_sample(emu) != 0:
            raise SystemExit(f"loader failed for ({b94}, {b95})")
        parsed = objects[0] + am.STRUCT
        r128 = emu.read32(parsed + STRUCT_REL_0)
        flag = emu.uc.mem_read(parsed + STRUCT_EXT_FLAG, 1)[0]
        r170 = emu.read32(parsed + STRUCT_EXT_REL_0)

        bind_hits: set[int] = set()

        def on_bind_read(_uc, _a, addr, _sz, _v, _d, _hits=bind_hits, _p=parsed) -> None:  # noqa: ANN001
            _hits.add(addr - _p)

        h_bind = emu.uc.hook_add(
            unicorn.UC_HOOK_MEM_READ, on_bind_read, begin=parsed, end=parsed + am.STRUCT_LEN - 1
        )
        sp.bind_layer(emu, 0)
        lay = emu.read32(sp.SYNTH_LAYER_TABLE)
        block = lay + am.BLOCK
        for sender in sm.SENDERS:
            ec.ast.call_preserving(emu, sender, block, max_insns=5_000_000)
        emu.uc.hook_del(h_bind)

        apply_reads: set[int] = set()
        written: dict[int, int] = {}

        def on_apply_read(_uc, _a, addr, _sz, _v, _d, _hits=apply_reads, _p=parsed) -> None:  # noqa: ANN001
            _hits.add(addr - _p)

        def on_write(_uc, _a, addr, _sz, val, _d, _w=written, _b=block) -> None:  # noqa: ANN001
            if addr >= _b:
                _w[addr - _b] = val & 0xFFFFFFFF

        emu.uc.hook_add(
            unicorn.UC_HOOK_MEM_READ, on_apply_read, begin=parsed, end=parsed + am.STRUCT_LEN - 1
        )
        emu.uc.hook_add(unicorn.UC_HOOK_MEM_WRITE, on_write, begin=lay, end=lay + 0xFFF)
        ec.ast.call_preserving(emu, am.APPLY, block, parsed, max_insns=5_000_000)

        if base_written is None:
            base_written = dict(written)
        diffs_vs_base = len(diff_words(base_written, written))

        active = ext_gate_active(b94, b95)
        want_r128 = rel98 if active else rel79
        ok = flag == int(active) and r128 == want_r128
        note = f"flag={flag}_r128={r128}_r170={r170}_match={int(ok)}"
        rows.append(
            FieldResult(
                kind="parser_gate",
                sample_len=len(raw),
                sty_byte=f"94={b94};95={b95}",
                struct_offset=STRUCT_EXT_FLAG,
                object_offset=am.STRUCT + STRUCT_EXT_FLAG,
                read_by_apply=int(STRUCT_EXT_FLAG in apply_reads),
                read_by_bind_or_senders=int(STRUCT_EXT_FLAG in bind_hits),
                apply_diffs=diffs_vs_base,
                note=note,
            )
        )
    return rows


def main(argv: list[str] | None = None) -> int:  # pragma: no cover - needs local firmware
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("code", type=Path)
    ap.add_argument("sram", type=Path)
    ap.add_argument("--cache", type=Path, required=True)
    ap.add_argument("--ns4b", type=Path, required=True)
    ap.add_argument("--csv", type=Path, required=True)
    ns = ap.parse_args(argv)

    with zipfile.ZipFile(ns.ns4b) as archive:
        data92 = archive.read(SAMPLE_92)
        data108 = archive.read(SAMPLE_108)

    rows: list[FieldResult] = []
    r92, _, _ = probe_sample(
        ns.code,
        ns.sram,
        ns.cache,
        data92,
        92,
        [
            ("3=0", STRUCT_AMP_VEL, {STRUCT_AMP_VEL: 0}),
            ("3=3", STRUCT_AMP_VEL, {STRUCT_AMP_VEL: 3}),
            ("7=0", STRUCT_VIB_RATE, {STRUCT_VIB_RATE: 0}),
            ("7=127", STRUCT_VIB_RATE, {STRUCT_VIB_RATE: 127}),
            ("79=100", STRUCT_REL_0, {STRUCT_REL_0: 100}),
        ],
    )
    rows.extend(r92)

    r108, _, _ = probe_sample(
        ns.code,
        ns.sram,
        ns.cache,
        data108,
        108,
        [
            ("3=3", STRUCT_AMP_VEL, {STRUCT_AMP_VEL: 3}),
            ("7=127", STRUCT_VIB_RATE, {STRUCT_VIB_RATE: 127}),
            ("79=100", STRUCT_REL_0, {STRUCT_REL_0: 100}),
            ("95=0", STRUCT_EXT_FLAG, {STRUCT_EXT_FLAG: b"\x00"}),
            ("98=100", STRUCT_EXT_REL_0, {STRUCT_EXT_REL_0: 100}),
        ],
    )
    rows.extend(r108)
    rows.extend(probe_ext_gates(ns.code, ns.sram, ns.cache, data108))

    ns.csv.write_text(
        CSV_HEADER + "\n" + "".join(r.to_csv() + "\n" for r in rows), encoding="utf-8"
    )
    print(f"{len(rows)} rows written to {ns.csv}")
    mismatches = [r for r in rows if r.kind == "parser_gate" and "match=0" in r.note]
    if mismatches:
        print(f"ERROR: {len(mismatches)} parser_gate row(s) did not match expected gate rule")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
