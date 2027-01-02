#!/usr/bin/env python3
"""Wave 16 verifier for provenance claims in `crates/nord-sharc/src/`.

Every checked number is parsed from the Rust source (constants and the doc text that carries the
`VERIFIED` tag) and compared with the user's local v1.66 firmware:
- `core/sdram.rs`: `BASE`, `LOADER_BASE` and the FX zero-fill / line pointer claim.
- `core/periph/ringdma.rs`: `CHAINS`, `DMA_BASE` and the two chain head records of the module table.
- `core/periph/fir_accel.rs`: the FIR0 TCB chain claim (4 TCBs, decoded lengths).
- `core/periph/epchain.rs`: `TCB_ALIAS` and the ARM init script record claim.
- `runner/pcm_feed.rs`: `ZONE_BLOCK`, `ZONE_STRIDE`, `UNITY_WORD` against the ARM boot log.
- `runner/live_presets.rs`, `runner/fx_run.rs`: preset entries against the loader stream headers.

Inputs: `bank0_CODE.bin` (the DSP images and their SRAM layouts are built from it in memory) and
`boot_log.jsonl` (`tools/arm_bulk_tables.py capture`). Defaults when `NS4_LLE_DIR` is set:
`arm/bank0_CODE.bin` and `boot_log.jsonl` under it; else `target/fw_unpacked/bank0_CODE.bin` and
`target/bulk/boot_log.jsonl`. When a default file is absent the script prints `SKIP` and exits 0,
but exits 2 under `NS4_REQUIRE_IMAGES=1` or when the path was given on the command line.
No firmware bytes or disassembly are printed or stored (D20/D128).
"""

from __future__ import annotations

import argparse
import json
import os
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_dsp_images  # noqa: E402
import ns4_dsp_ldr  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SHARC_SRC = ROOT / "crates" / "nord-sharc" / "src"
LOAD_BASE = 0xC000_0000


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def doc_text(source: str) -> str:
    """The doc comments of a Rust file as one line, comment markers and wrapping removed."""
    lines = re.findall(r"^\s*//[/!] ?(.*)$", source, re.MULTILINE)
    return " ".join(" ".join(lines).split())


def _num(text: str) -> int:
    return int(text.replace("_", "").replace(",", ""), 0)


def _claim(doc: str, pattern: str, what: str) -> tuple[str, ...]:
    m = re.search(pattern, doc)
    if not m:
        raise ValueError(f"could not parse the doc claim: {what}")
    return m.groups()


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


def parse_sdram(source: str) -> dict[str, int]:
    keys = ("bytes", "lines", "words", "word_bytes", "zero1", "zero2")
    keys += ("ptr1", "stride1", "ptr2", "stride2", "count")
    got = _claim(
        doc_text(source),
        r"zero-fills exactly ([\d,]+) B = (\d+) lines x (0x\w+) words x (\d+) B at `(0x\w+)` "
        r"\(first core section\) and `(0x\w+)` \(second\), and the SRAM image of FX Core1 holds "
        r"the words `(0x\w+) \+ (0x\w+) k` and of Core2 `(0x\w+) \+ (0x\w+) k` \(k < (\d+)\)",
        "sdram FX zero-fill",
    )
    out = {k: _num(v) for k, v in zip(keys, got, strict=True)}
    out["BASE"] = _parse_int_const(source, "BASE")
    out["LOADER_BASE"] = _parse_int_const(source, "LOADER_BASE")
    return out


def parse_ringdma(source: str) -> dict[str, object]:
    records = _claim(
        doc_text(source),
        r"hold the records `([^`]+)` and `([^`]+)` at \[`CHAINS`\]",
        "ringdma chain head records",
    )
    return {
        "records": [tuple(_num(w.strip()) for w in r.split(",")) for r in records],
        "CHAINS": _parse_u32_array_const(source, "CHAINS"),
        "DMA_BASE": _parse_int_const(source, "DMA_BASE"),
    }


def parse_fir_accel(source: str) -> dict[str, object]:
    doc = doc_text(source)
    (order,) = _claim(doc, r"TCB word order \(`([^`]+)` at `top-", "FIR TCB word order")
    (head,) = _claim(doc, r"writes `DM\(0x310C_3070\) = (0x\w+)`", "FIR chain head")
    lengths = _claim(
        doc,
        r"circular over (\d+) TCBs; in each, `CC` is (\d+), `OL` (\d+), `IL` (\d+), and `CTL2` "
        r"decodes to (\d+) taps and a window of (\d+) samples",
        "FIR chain lengths",
    )
    out: dict[str, object] = {"order": [w.strip() for w in order.split(",")], "head": _num(head)}
    keys = ("tcbs", "CC", "OL", "IL", "taps", "window")
    out.update({k: _num(v) for k, v in zip(keys, lengths, strict=True)})
    for name in ("DMA_BASE", "DMA_TAG_MASK", "DMA_WORD_MASK", "TCB_WORDS"):
        out[name] = _parse_int_const(source, name)
    return out


def parse_epchain(source: str) -> dict[str, object]:
    doc = doc_text(source)
    record = _claim(
        doc,
        r"\((\d+) slots x (\d+) TCBs, (\d+) words per slot from `DM\((0x\w+)\)`\) comes from the "
        r"ARM init script record at `bank0_CODE@(0x\w+)` \(type (\d+), (\d+) words\)",
        "epchain init script record",
    )
    keys = ("slots", "tcbs", "slot_words", "dm_base", "address", "type", "nwords")
    out: dict[str, object] = {k: _num(v) for k, v in zip(keys, record, strict=True)}
    (order,) = _claim(doc, r"TCB storage order ascending `([^`]+)`", "epchain TCB order")
    out["order"] = [w.strip() for w in order.split(",")]
    (alias,) = _claim(doc, r"sits in normal word DM at `(0x\w+) \+ p`", "epchain alias")
    links = _claim(
        doc, r"the (\d+) non-null chain pointers of the (\d+) TCBs", "epchain link count"
    )
    out["alias"] = _num(alias)
    out["links"], out["total"] = (_num(v) for v in links)
    out["ADDR_MASK"] = _parse_int_const(source, "ADDR_MASK")
    out["TCB_ALIAS"] = _parse_int_const(source, "TCB_ALIAS")
    return out


def parse_pcm_feed(source: str) -> dict[str, object]:
    doc = doc_text(source)
    words = _claim(
        doc, r"last write to words (\d+) and (\d+) of each of (\d+) pair blocks", "zone words"
    )
    (unity,) = _claim(doc, r"ARM boot writes to every voice \(([\d.]+)\)", "unity value")
    return {
        "offsets": (int(words[0]), int(words[1])),
        "pairs": int(words[2]),
        "unity": float(unity),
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
        out[fn_name] = _num(m.group(1))
    for const_name in ("FX1", "FX2"):
        m = re.search(
            rf"pub\s+const\s+{const_name}\s*:\s*FxCore\s*=\s*FxCore\s*\{{.*?entry:\s*(0x[0-9a-fA-F_]+)",
            fx_run_src,
            re.DOTALL,
        )
        if not m:
            raise ValueError(f"could not parse entry for {const_name}")
        out[const_name] = _num(m.group(1))
    (same,) = _claim(
        doc_text(live_presets_src),
        r"PNO core 2 has the same loader entry `(0x\w+)`",
        "PNO core 2 entry",
    )
    out["pno_core2_doc"] = _num(same)
    return out


def verify_sdram(
    claim: dict[str, int], fx_ldr: bytes, fx_srams: dict[int, bytes]
) -> list[CheckResult]:
    blocks, end = ns4_dsp_ldr.parse_blocks(fx_ldr)
    sections = ns4_dsp_ldr.split_cores(blocks)
    if end != len(fx_ldr) or len(sections) != 2:
        return [CheckResult("sdram.fx_zero_fill", False, "FX stream is not two core sections")]
    size = claim["lines"] * claim["words"] * claim["word_bytes"]
    fills = [
        any(
            b.kind == ns4_dsp_ldr.ZERO and b.address == addr and b.count == claim["bytes"]
            for b in section
        )
        for section, addr in zip(sections, (claim["zero1"], claim["zero2"]), strict=True)
    ]
    results = [
        CheckResult(
            "sdram.fx_zero_fill",
            size == claim["bytes"] and all(fills),
            f"zero-fill of {claim['bytes']} B found per section: {fills}",
        )
    ]

    ptr_ok = 0
    for core in (1, 2):
        sram = fx_srams[core]
        present = set(struct.unpack(f"<{len(sram) // 4}I", sram[: len(sram) // 4 * 4]))
        for k in range(claim["count"]):
            addr = claim[f"ptr{core}"] + claim[f"stride{core}"] * k
            mapped = claim["LOADER_BASE"] + 4 * (addr - claim["BASE"])
            line = claim[f"zero{core}"] + claim["word_bytes"] * claim["words"] * k
            if mapped == line and addr in present:
                ptr_ok += 1
    total = 2 * claim["count"]
    results.append(
        CheckResult(
            "sdram.fx_reverb_mapping",
            claim["count"] == claim["lines"] and ptr_ok == total,
            f"line words present and mapped: {ptr_ok}/{total}",
        )
    )
    return results


def verify_ringdma(claim: dict, sram: bytes) -> list[CheckResult]:
    chains, records, dma_base = claim["CHAINS"], claim["records"], claim["DMA_BASE"]
    matched = 0
    if len(chains) == len(records) == 2:
        for head, rec in zip(chains, records, strict=True):
            if len(rec) != 4 or head * 4 + 16 > len(sram):
                continue
            tags = all(w & 0xFF00_0000 == dma_base for w in rec[1:3])
            if tags and struct.unpack_from("<4I", sram, head * 4) == rec:
                matched += 1
    return [CheckResult("ringdma.pno_chain_heads", matched == 2, f"records matched: {matched}/2")]


def verify_fir_accel(claim: dict, sram: bytes) -> list[CheckResult]:
    order, n = claim["order"], claim["TCB_WORDS"]
    name = "fir_accel.pno_tcb_chain"
    if len(order) != n:
        return [CheckResult(name, False, f"{len(order)} word names for a {n} word TCB")]
    at = {word: i for i, word in enumerate(order)}
    head = claim["head"] & claim["DMA_WORD_MASK"]
    top, seen, ok = head, [], 0
    while top not in seen and len(seen) <= claim["tcbs"]:
        if top < n - 1 or (top + 1) * 4 > len(sram):
            break
        seen.append(top)
        w = struct.unpack_from(f"<{n}I", sram, (top - (n - 1)) * 4)
        pointers = ("CP", "CI", "OB", "OI", "IB", "II")
        ctl2 = w[at["CTL2"]]
        if (
            all(w[at[p]] & claim["DMA_TAG_MASK"] == claim["DMA_BASE"] for p in pointers)
            and all(w[at[f]] == claim[f] for f in ("CC", "OL", "IL"))
            and (ctl2 & 0xFFF) + 1 == claim["taps"]
            and ((ctl2 >> 14) & 0x3FF) + 1 == claim["window"]
        ):
            ok += 1
        top = w[at["CP"]] & claim["DMA_WORD_MASK"]
    circular = top == head and len(seen) == claim["tcbs"]
    return [
        CheckResult(
            name,
            circular and ok == claim["tcbs"],
            f"chain of {len(seen)} TCBs, circular={circular}, fields match in {ok}",
        )
    ]


def verify_epchain(claim: dict, bank0: bytes) -> list[CheckResult]:
    name = "epchain.tcb_alias_chain"
    offset = claim["address"] - LOAD_BASE
    nwords, tcbs, slots = claim["nwords"], claim["tcbs"], claim["slots"]
    tcb_words = claim["slot_words"] // tcbs
    if offset < 0 or offset + 12 + nwords * 4 > len(bank0):
        return [CheckResult(name, False, "init record outside bank0_CODE")]
    header = struct.unpack_from("<3I", bank0, offset)
    want = (claim["type"], nwords, claim["dm_base"])
    if header != want or nwords != slots * claim["slot_words"] or tcb_words != len(claim["order"]):
        return [CheckResult(name, False, "record header or shape differs from the claim")]
    words = struct.unpack_from(f"<{nwords}I", bank0, offset + 12)
    ii = claim["order"].index("II")
    links = ends = 0
    for t in range(slots * tcbs):
        cp = words[t * tcb_words]
        if t % tcbs == tcbs - 1:
            ends += cp == 0
            continue
        target = claim["dm_base"] + (t + 1) * tcb_words + ii - claim["TCB_ALIAS"]
        links += cp != 0 and cp & claim["ADDR_MASK"] == target
    ok = (
        claim["alias"] == claim["TCB_ALIAS"]
        and claim["total"] == slots * tcbs
        and claim["links"] == links == slots * (tcbs - 1)
        and ends == slots
    )
    return [CheckResult(name, ok, f"links {links}, null ends {ends}/{slots}")]


def verify_pcm_feed(claim: dict, boot_log_path: Path) -> list[CheckResult]:
    sy_writes: dict[int, int] = {}
    with boot_log_path.open(encoding="utf-8") as fh:
        for line in fh:
            rec = json.loads(line)
            if rec.get("chip") == "SY" and "w2" in rec:
                sy_writes[int(rec["dm"], 16)] = int(rec["w2"], 16)

    unity = claim["UNITY_WORD"]
    value_ok = struct.unpack("<I", struct.pack("<f", claim["unity"]))[0] == unity
    total = claim["pairs"] * len(claim["offsets"])
    matched = sum(
        sy_writes.get(claim["ZONE_BLOCK"] + claim["ZONE_STRIDE"] * pair + off) == unity
        for pair in range(claim["pairs"])
        for off in claim["offsets"]
    )
    return [
        CheckResult(
            "pcm_feed.sy_zone_boot_init",
            value_ok and total > 0 and matched == total,
            f"zone words matched: {matched}/{total}, value matches the doc: {value_ok}",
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
        ("preset.FX1_entry", fx_sec[0], entries["FX1"]),
        ("preset.FX2_entry", fx_sec[1], entries["FX2"]),
        ("preset.pno_entry", pno_sec[0], entries["pno_preset"]),
        ("preset.pno_core2_entry", pno_sec[1], entries["org_preset"]),
        ("preset.pno_core2_doc", pno_sec[1], entries["pno_core2_doc"]),
        ("preset.org1_entry", org_sec[0], entries["org1_preset"]),
        ("preset.org_entry", org_sec[1], entries["org_preset"]),
    ]
    return [
        CheckResult(name, got == exp, f"LDR=0x{got:06x} rs=0x{exp:06x}")
        for name, got, exp in checks
    ]


def run_all(
    bank0_path: Path, boot_log_path: Path, sharc_src: Path = SHARC_SRC
) -> list[CheckResult]:
    def src(*parts: str) -> str:
        return sharc_src.joinpath(*parts).read_text(encoding="utf-8")

    bank0 = bank0_path.read_bytes()
    chain = ns4_dsp_images.find_chain(bank0)
    names = ("FX", "PNO", "ORG")
    if len(chain) < len(names):
        return [CheckResult("images", False, "no DSP image chain in bank0_CODE")]
    ldr = {n: bank0[off : off + size] for n, (off, size) in zip(names, chain, strict=False)}

    def sram(chip: str, core: int) -> bytes:
        blocks, _ = ns4_dsp_ldr.parse_blocks(ldr[chip])
        return bytes(ns4_dsp_ldr.sram_image(ldr[chip], ns4_dsp_ldr.split_cores(blocks)[core]))

    pno1 = sram("PNO", 0)
    entries = parse_preset_entries(src("runner", "live_presets.rs"), src("runner", "fx_run.rs"))
    return [
        *verify_sdram(
            parse_sdram(src("core", "sdram.rs")), ldr["FX"], {1: sram("FX", 0), 2: sram("FX", 1)}
        ),
        *verify_ringdma(parse_ringdma(src("core", "periph", "ringdma.rs")), pno1),
        *verify_fir_accel(parse_fir_accel(src("core", "periph", "fir_accel.rs")), pno1),
        *verify_epchain(parse_epchain(src("core", "periph", "epchain.rs")), bank0),
        *verify_pcm_feed(parse_pcm_feed(src("runner", "pcm_feed.rs")), boot_log_path),
        *verify_preset_entries(entries, ldr),
    ]


def default_paths() -> tuple[Path, Path]:
    """`(bank0_CODE.bin, boot_log.jsonl)`, honouring `NS4_LLE_DIR`."""
    lle = os.environ.get("NS4_LLE_DIR", "").strip()
    if lle:
        return Path(lle) / "arm" / "bank0_CODE.bin", Path(lle) / "boot_log.jsonl"
    return (
        ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin",
        ROOT / "target" / "bulk" / "boot_log.jsonl",
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bank0", type=Path, default=None, help="Override bank0_CODE.bin path")
    parser.add_argument("--boot-log", type=Path, default=None, help="Override boot_log.jsonl path")
    args = parser.parse_args(argv)

    default_bank0, default_log = default_paths()
    bank0, boot_log = args.bank0 or default_bank0, args.boot_log or default_log
    missing = [p for p in (bank0, boot_log) if not p.is_file()]
    if missing:
        explicit = args.bank0 is not None or args.boot_log is not None
        if explicit or os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1":
            for p in missing:
                print(f"ERROR: missing input: {p}", file=sys.stderr)
            return 2
        print(f"SKIP: local firmware data absent ({len(missing)} missing, e.g. {missing[0]})")
        return 0

    results = run_all(bank0, boot_log)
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
