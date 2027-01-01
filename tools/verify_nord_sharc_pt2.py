#!/usr/bin/env python3
"""Verify the Wave 17 `crates/nord-sharc/src/` provenance claims against local OS v1.66 data.

    uv run python tools/verify_nord_sharc_pt2.py [--bank0 FILE]

Every checked value is parsed from the Rust constants and the doc text that carries the `VERIFIED`
tag. The DSP images and their flat SRAM layouts are built in memory from `bank0_CODE.bin`:
- `runner/audio_bus_voice.rs`: `VOICE_BASE`, `VOICE_STRIDE`, `BUS_BASE` against the voice table of
  ORG core 1, ORG core 2 and PNO core 2.
- `runner/live_smp.rs`: `RING_POINTER`, `RING_HALVES[0]`, `UNIT_WORDS` against the SMP image.
- `bin/sharc_ref/pcm_ring.rs`: the initial phase word and the credit pointer against the SY image,
  and the phase arithmetic against `RING_FRAMES`.

Default input: `$NS4_LLE_DIR/arm/bank0_CODE.bin` when `NS4_LLE_DIR` is set, else
`target/fw_unpacked/bank0_CODE.bin`. When it is absent the script prints `SKIP` and exits 0, but
exits 2 under `NS4_REQUIRE_IMAGES=1` or when the path was given on the command line.
Never prints or stores firmware bytes or disassembly (D20, D128).
"""

from __future__ import annotations

import argparse
import os
import re
import struct
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ns4_dsp_images  # noqa: E402
import ns4_dsp_ldr  # noqa: E402
import ns4_dsp_raw  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
SHARC_SRC = ROOT / "crates" / "nord-sharc" / "src"


@dataclass(frozen=True)
class CheckResult:
    name: str
    ok: bool
    detail: str


def doc_text(source: str) -> str:
    """The doc comments of a Rust file as one line, comment markers and wrapping removed."""
    lines = re.findall(r"^\s*//[/!] ?(.*)$", source, re.MULTILINE)
    return " ".join(" ".join(lines).split())


def item_doc(source: str, name: str) -> str:
    """The `///` block directly above `const name`, as one line."""
    m = re.search(rf"((?:^///.*\n)+)(?:pub(?:\([^)]*\))? )?const {name}\b", source, re.MULTILINE)
    if not m:
        raise ValueError(f"no doc comment above const {name}")
    return doc_text(m.group(1))


def _num(text: str) -> int:
    return int(text.replace("_", ""), 0)


def _claim(doc: str, pattern: str, what: str) -> tuple[str, ...]:
    m = re.search(pattern, doc)
    if not m:
        raise ValueError(f"could not parse the doc claim: {what}")
    return m.groups()


def _const(source: str, name: str) -> int:
    pattern = rf"^(?:pub(?:\([^)]*\))? )?const {name}: \w+ = (\w+);"
    m = re.search(pattern, source, re.MULTILINE)
    if not m:
        raise ValueError(f"constant {name} not found")
    return _num(m.group(1))


def parse_voice(source: str) -> dict[str, int]:
    got = _claim(
        item_doc(source, "VOICE_BASE"),
        r"voice table at DM word `(0x\w+)` \((\d+) slots of `(0x\w+)` words\).*?"
        r"`VOICE_BASE \+ (\d+) \+ c \* VOICE_STRIDE`",
        "voice table",
    )
    out = dict(zip(("table", "slots", "slot_words", "record"), map(_num, got), strict=True))
    for name in ("VOICE_BASE", "VOICE_STRIDE", "BUS_BASE"):
        out[name] = _const(source, name)
    return out


def parse_smp(source: str) -> dict[str, int]:
    out = {}
    for name in ("RING_POINTER", "RING_HALVES", "UNIT_WORDS"):
        (at,) = _claim(item_doc(source, name), r"at byte `(0x\w+)`", f"{name} offset")
        out[f"{name}_at"] = _num(at)
    halves = re.search(r"^pub const RING_HALVES: \[u32; 2\] = \[(\w+), \w+\];", source, re.M)
    if not halves:
        raise ValueError("array RING_HALVES not found")
    out["RING_HALVES"] = _num(halves.group(1))
    for name in ("RING_POINTER", "UNIT_WORDS"):
        out[name] = _const(source, name)
    return out


def parse_pcm(source: str) -> dict[str, float]:
    doc = doc_text(source)
    at, word, frame, back, modulus = _claim(
        doc,
        r"at byte `(0x\w+)` the word `(0x\w+)` = frame ([\d.]+) = `(-[\d.]+)` mod (\d+)",
        "initial phase word",
    )
    pointer, pointer_at = _claim(
        doc, r"holds the address `(0x\w+)` at byte `(0x\w+)`", "credit pointer"
    )
    return {
        "phase_at": _num(at),
        "phase": _num(word),
        "frame": float(frame),
        "back": float(back),
        "modulus": _num(modulus),
        "pointer": _num(pointer),
        "pointer_at": _num(pointer_at),
        "RING_FRAMES": _const(source, "RING_FRAMES"),
    }


def parcels(sram: bytes, off: int) -> int | None:
    """The 32 bit value stored as two 16 bit parcels, high first; `None` outside the image."""
    if off < 0 or off + 4 > len(sram):
        return None
    hi, lo = struct.unpack_from("<HH", sram, off)
    return (hi << 16) | lo


def check_voice_table(claim: dict[str, int], srams: dict[str, bytes]) -> CheckResult:
    def matches(sram: bytes, c: int) -> bool:
        start = 4 * (claim["table"] + c * claim["slot_words"])
        if start + 24 > len(sram):
            return False
        words = struct.unpack_from("<6I", sram, start)
        base = claim["VOICE_BASE"] + c * claim["VOICE_STRIDE"]
        return (
            words[0] == base + claim["record"]
            and words[2] == words[3] == claim["BUS_BASE"]
            and words[4] == words[5] == base
        )

    bad = []
    for name, sram in srams.items():
        found = 0
        while matches(sram, found):
            found += 1
        if found != claim["slots"]:
            bad.append(f"{name}={found}")
    return CheckResult(
        "audio_bus_voice_table",
        bool(srams) and not bad,
        f"{claim['slots']} slots in {len(srams)} tone SRAMs" if not bad else "; ".join(bad),
    )


def check_smp_ring(claim: dict[str, int], sram: bytes) -> CheckResult:
    names = ("RING_POINTER", "RING_HALVES", "UNIT_WORDS")
    bad = [n for n in names if parcels(sram, claim[f"{n}_at"]) != claim[n]]
    return CheckResult("live_smp_ring", not bad, "3/3" if not bad else f"mismatch: {bad}")


def check_pcm_ring(claim: dict[str, float], sram: bytes) -> CheckResult:
    phase = int(claim["phase"])
    frame = phase / (1 << 25)
    phase_ok = (
        parcels(sram, int(claim["phase_at"])) == phase
        and claim["RING_FRAMES"] == claim["modulus"]
        and frame == claim["frame"] == claim["back"] % claim["modulus"]
    )
    credit_ok = parcels(sram, int(claim["pointer_at"])) == claim["pointer"]
    return CheckResult(
        "pcm_ring_sy_constants",
        phase_ok and credit_ok,
        f"initial phase={phase_ok} credit pointer={credit_ok}",
    )


def run_all(bank0: bytes, sharc_src: Path = SHARC_SRC) -> list[CheckResult]:
    def src(*parts: str) -> str:
        return sharc_src.joinpath(*parts).read_text(encoding="utf-8")

    chain = ns4_dsp_images.find_chain(bank0)
    if len(chain) < 5:
        return [CheckResult("images", False, "no DSP image chain in bank0_CODE")]
    img = [bank0[off : off + size] for off, size in chain]

    def tone(index: int, core: int) -> bytes:
        blocks, _ = ns4_dsp_ldr.parse_blocks(img[index])
        cores = ns4_dsp_ldr.split_cores(blocks)
        return bytes(ns4_dsp_ldr.sram_image(img[index], cores[core]))

    srams = {"PNO core 2": tone(1, 1), "ORG core 1": tone(2, 0), "ORG core 2": tone(2, 1)}
    return [
        check_voice_table(parse_voice(src("runner", "audio_bus_voice.rs")), srams),
        check_smp_ring(parse_smp(src("runner", "live_smp.rs")), ns4_dsp_raw.sram_image(img[4])),
        check_pcm_ring(
            parse_pcm(src("bin", "sharc_ref", "pcm_ring.rs")), ns4_dsp_raw.sram_image(img[3])
        ),
    ]


def default_bank0() -> Path:
    """`bank0_CODE.bin`, honouring `NS4_LLE_DIR`."""
    lle = os.environ.get("NS4_LLE_DIR", "").strip()
    if lle:
        return Path(lle) / "arm" / "bank0_CODE.bin"
    return ROOT / "target" / "fw_unpacked" / "bank0_CODE.bin"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--bank0", type=Path, default=None, help="Path to bank0_CODE.bin")
    args = ap.parse_args(argv)

    bank0 = args.bank0 or default_bank0()
    if not bank0.is_file():
        if args.bank0 is not None or os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1":
            print(f"ERROR: missing input: {bank0}", file=sys.stderr)
            return 2
        print(f"SKIP: local firmware data absent: {bank0}")
        return 0

    results = run_all(bank0.read_bytes())
    for r in results:
        print(f"{'PASS' if r.ok else 'FAIL'} {r.name}: {r.detail}")
    failed = sum(not r.ok for r in results)
    print(f"summary: {len(results) - failed}/{len(results)} passed")
    return 1 if failed else 0


if __name__ == "__main__":
    raise SystemExit(main())
