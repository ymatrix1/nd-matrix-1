#!/usr/bin/env python3
"""Verify promoted provenance markers in crates/nord-plugin/src/ and crates/nord-tools/src/.

Reads the values from the Rust sources and checks them against OS v1.66 ``bank0_CODE.bin``
(loaded at ``0xC000_0000``) and ``docs/research/arm-edit-params.csv``:

1. ``fx_sharing_params.rs``: the ``SyncDivisionSel`` order and ``DELAY_SYNC_BEATS``
   (``nord-core/src/fx/tables.rs``) against the ratio table at ``0x2B9A00`` (non-swing entries);
   the swing entries against the values the doc comment states for both sides.
2. ``arm_sound_probe/watch.rs``: every ``WATCH`` address by its kind (entry that pushes ``lr``,
   referenced entry, branch target, ``BL`` to core select, return site, object access), the
   ``KIND_WORD`` / ``KIND_BYTE`` / ``INFO_FLAG`` offsets as base ``add`` immediate plus access
   offset, and no other return in the span of each ``CAPTURE_PCS`` site. The labels themselves are
   not checked.
3. ``synth_usage/raw_bits.rs``: ``FIELDS`` widths against the CSV (``w74``); offsets and widths
   against the chain of ``tools/ns4_fw_order_check.py``, whose field order is checked against the
   firmware name tables. The absolute offsets stay EMPIRICAL.
4. ``sample_style_probe.rs``: the widths of the sample and octave reads against the CSV, their
   offsets against the same chain, and ``SOUND_BASE`` / ``SOUND_STRIDE`` against ``raw_bits.rs``
   (two Rust copies, consistency only).

Instructions are decoded into their fields; no firmware word is stored or printed (D20/D128).

Exit codes: 0 passed, or a default input is absent (SKIP); 1 a check failed, or a check was
skipped under ``NS4_REQUIRE_IMAGES=1``; 2 an explicit ``--firmware`` or ``--csv`` is missing.
"""

from __future__ import annotations

import argparse
import csv
import os
import re
import struct
import sys
from pathlib import Path

from ns4_fw_order_check import BUFFERS, check_firmware

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FW = "target/fw_unpacked/bank0_CODE.bin"
DEFAULT_CSV = "docs/research/arm-edit-params.csv"

FX_RS = "crates/nord-plugin/src/fx_sharing_params.rs"
TABLES_RS = "crates/nord-core/src/fx/tables.rs"
WATCH_RS = "crates/nord-tools/src/bin/arm_sound_probe/watch.rs"
RAW_RS = "crates/nord-tools/src/synth_usage/raw_bits.rs"
STYLE_RS = "crates/nord-tools/src/bin/sample_style_probe.rs"

CODE_BASE = 0xC000_0000
MANAGER_VTABLE = 0xC02B_06D0
RATIO_BITS_OFF = 0x2B_9A00
BASE_ADD_SPAN = 0x1000  # bytes searched backwards for the `add` that forms a base register

PUSH_FIRST = {
    "piano voice allocation",
    "serial send to the DSP (polls a GPIO bit)",
    "MIDI note-on handler (control: the note arrives)",
    "key object slot 3 (control: key object reached)",
    "library file read",
    "library directory lookup",
    "loader op 4 (reset pool, scan volumes)",
    "volume scan",
    "loader op 1 (load one file)",
    "core select(core, id, arg)",
    "key path DSP post (note on)",
    "piano voice start",
    "piano key event",
    "level method, class row 0xC02A1D20 (kind 4)",
}
# entries whose push is not the first instruction: they must be the target of a reference
DISPATCH = "loader dispatch(manager, op, ..)"
REFERENCED = {
    DISPATCH,
    "binder (stores [core+4])",
    "piano voice frame",
    "level method of another class row (Python: never)",
}
BRANCH_TARGET = "kind test branch ([P+0x6424])"
INFO_COPY = "copy of the information block (flag [P+0x5F0E])"
KIND_WRITE = "write of the class kind byte"
CORE_SELECT = "core select(core, id, arg)"
CALLER_PREFIX = "select caller:"
RETURNS = {
    "firmware directory lookup return (r0=result)": "library directory lookup",
    "firmware file read return (r0=result)": "library file read",
}

# raw_bits.rs key -> CSV parameter name
RAW_FIELD_MAP = {
    "raw.pstick_enable": "Edt_Syn_kPStickEnable",
    "raw.pitch_stick_range": "Edt_Syn_kPitchStickRange",
    "raw.kb_hold_layer": "Edt_Syn_kKbdHoldEnableLayer",
    "raw.smp_dynamic": "Edt_Syn_kSmpDynamic",
    "raw.smp_timbre": "Edt_Syn_kSmpTimbre",
}
# bits read on top of the CSV width, as a diagnostic
EXTRA_BITS = {"Edt_Syn_kSmpTimbre": 1}


def chain_fields() -> dict[str, tuple[str, int, int]]:
    """CSV name -> (block `L` / `S`, bit offset, width) of the firmware order chain."""
    letters = {"layer": "L", "sound": "S"}
    return {e.fw_name: (letters[k], e.offset, e.width) for k, c in BUFFERS.values() for e in c}


def _int(text: str) -> int:
    return int(text.replace("_", ""), 0)


def _search(src: str, pattern: str, what: str) -> re.Match[str]:
    m = re.search(pattern, src, re.DOTALL)
    if not m:
        raise ValueError(f"{what} not found")
    return m


def _doc_text(src: str) -> str:
    return " ".join(" ".join(re.findall(r"^\s*///(.*)$", src, re.M)).split())


def _const(src: str, name: str) -> int:
    pat = rf"const\s+{re.escape(name)}\s*:\s*\w+\s*=\s*(0x[0-9A-Fa-f_]+|\d+)\s*;"
    return _int(_search(src, pat, f"constant {name}")[1])


def parse_sync_labels(src: str) -> list[str]:
    body = _search(src, r"pub enum SyncDivisionSel\s*\{(.*?)\n\}", "SyncDivisionSel")[1]
    return re.findall(r'#\[name\s*=\s*"([^"]+)"\]', body)[1:]  # drop "Use Division"


def parse_delay_beats(src: str) -> list[float]:
    body = _search(src, r"const DELAY_SYNC_BEATS[^=]+=\s*\[(.*?)\];", "DELAY_SYNC_BEATS")[1]
    out = []
    for item in filter(None, (x.strip() for x in body.split(","))):
        num, _, den = item.partition("/")
        out.append(float(num) / float(den or 1))
    return out


def label_beats(label: str) -> float | None:
    """Beats of a straight, dotted (`D`) or triplet (`T`) label; None for swing (`S`)."""
    m = _search(label, r"^(\d+)/(\d+)(?: ([DTS]))?$", f"division label {label!r}")
    if m[3] == "S":
        return None
    return 4 * int(m[1]) / int(m[2]) * {None: 1.0, "D": 1.5, "T": 2 / 3}[m[3]]


def parse_watch(src: str) -> list[tuple[int, str]]:
    body = _search(src, r"pub const WATCH\s*:[^=]+=\s*\[(.*?)\];", "WATCH")[1]
    pat = r"\(\s*(0x[0-9A-Fa-f_]+)\s*,\s*\"([^\"]+)\"\s*,?\s*\)"
    return [(_int(pc), label) for pc, label in re.findall(pat, body)]


def parse_capture_pcs(src: str) -> list[int]:
    body = _search(src, r"pub const CAPTURE_PCS\s*:[^=]+=\s*\[(.*?)\];", "CAPTURE_PCS")[1]
    return [_int(x) for x in re.findall(r"0x[0-9A-Fa-f_]+", body)]


def parse_raw_fields(src: str) -> list[tuple[str, str, int, int]]:
    body = _search(src, r"const FIELDS\s*:[^=]+=\s*\[(.*?)\];", "FIELDS")[1]
    pat = r'\(\s*"([^"]+)"\s*,\s*\'([LS])\'\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*(?:true|false)\s*\)'
    return [(k, b, int(o), int(w)) for k, b, o, w in re.findall(pat, body)]


def load_csv(csv_path: Path) -> dict[str, tuple[int, int]]:
    """Parameter name -> (`w74` width, row index)."""
    with csv_path.open(newline="", encoding="utf-8") as f:
        return {
            r["name"]: (int(r["w70;w74;w78"].split(";")[1]), int(r["index"]))
            for r in csv.DictReader(f)
        }


# --- ARM decoding (ISA fields only) -------------------------------------------------------


def _word(fw: bytes, addr: int) -> int:
    off = addr - CODE_BASE
    if off < 0 or off + 4 > len(fw):
        raise ValueError(f"address {addr:#010x} out of bounds for image of size {len(fw):#x}")
    return struct.unpack_from("<I", fw, off)[0]


def pushes_lr(w: int) -> bool:
    """`stmdb sp!, {.., lr}` or `str lr, [sp, #-4]!`."""
    stm = (w >> 16) & 0xFFF == 0x92D and bool(w & (1 << 14))
    single = (w >> 16) & 0xFFF == 0x52D and (w >> 12) & 0xF == 14 and w & 0xFFF == 4
    return stm or single


def returns(w: int) -> bool:
    """`ldmia sp!, {.., pc}` or `bx lr`, any condition."""
    pop = (w >> 16) & 0xFFF == 0x8BD and bool(w & (1 << 15))
    bx = (w >> 4) & 0xFFFFFF == 0x12FFF1 and w & 0xF == 14
    return pop or bx


def branch_target(w: int, pc: int) -> int | None:
    """Target of a `B` / `BL` at `pc`, else None."""
    if (w >> 25) & 7 != 5 or w >> 28 == 0xF:
        return None
    imm = w & 0xFF_FFFF
    return (pc + 8 + 4 * (imm - ((imm & 0x80_0000) << 1))) & 0xFFFF_FFFF


def branch_sources(fw: bytes, targets: set[int]) -> dict[int, int]:
    """Number of `B` / `BL` in the image and of aligned words equal to each target."""
    found = dict.fromkeys(targets, 0)
    for i, (w,) in enumerate(struct.iter_unpack("<I", fw[: len(fw) // 4 * 4])):
        if w in found:
            found[w] += 1
        t = branch_target(w, CODE_BASE + 4 * i)
        if t in found:
            found[t] += 1
    return found


def access(w: int) -> tuple[bool, bool, int, int, int] | None:
    """(load, byte, rn, rd, offset) of an immediate, pre-indexed, upward `LDR` / `STR`."""
    if (w >> 25) & 7 != 2 or not w & (1 << 24) or not w & (1 << 23) or w & (1 << 21):
        return None
    return bool(w & (1 << 20)), bool(w & (1 << 22)), (w >> 16) & 0xF, (w >> 12) & 0xF, w & 0xFFF


def base_add(fw: bytes, site: int, reg: int) -> int | None:
    """Immediate of the nearest `add reg, rx, #imm` before `site`."""
    for addr in range(site - 4, max(CODE_BASE, site - BASE_ADD_SPAN) - 4, -4):
        w = _word(fw, addr)
        if (w >> 20) & 0xFF == 0x28 and (w >> 12) & 0xF == reg:
            rot, imm = 2 * ((w >> 8) & 0xF), w & 0xFF
            return ((imm >> rot) | (imm << (32 - rot))) & 0xFFFF_FFFF if rot else imm
    return None


# --- checks -------------------------------------------------------------------------------


def check_sync_divisions(root: Path, fw: bytes) -> list[str]:
    src = (root / FX_RS).read_text(encoding="utf-8")
    labels = parse_sync_labels(src)
    engine = parse_delay_beats((root / TABLES_RS).read_text(encoding="utf-8"))
    n = len(engine)
    if len(labels) != n:
        return [f"{len(labels)} SyncDivisionSel divisions, {n} DELAY_SYNC_BEATS entries"]
    if RATIO_BITS_OFF + n * 4 > len(fw):
        return ["bank0_CODE.bin: truncated before the ratio table"]
    beats = [r * 4.0 for r in struct.unpack_from(f"<{n}f", fw, RATIO_BITS_OFF)]
    doc = _doc_text(src)
    m = _search(doc, r"hold `([\d./]+)` whole notes", "swing lengths in the doc")
    swing_fw = [float(x) * 4 for x in m[1].split("/")]
    m = _search(doc, r"vs `([^`]+)` placeholders", "swing placeholders in the doc")
    swing_engine = [int(a) / int(b) for a, b in re.findall(r"(\d+)/(\d+)", m[1])]

    errors = []
    swing = 0
    for i, (label, eng, got) in enumerate(zip(labels, engine, beats)):
        exp = label_beats(label)
        if exp is None:
            want_fw = swing_fw[swing] if swing < len(swing_fw) else None
            want_eng = swing_engine[swing] if swing < len(swing_engine) else None
            swing += 1
        else:
            want_fw = want_eng = exp
        for what, have, want in (("firmware", got, want_fw), ("DELAY_SYNC_BEATS", eng, want_eng)):
            if want is None or abs(have - want) > 1e-5:
                errors.append(f"division {i} {label!r}: {what}={have:.6f}, expected {want}")
    if swing != len(swing_fw) or swing != len(swing_engine):
        errors.append(f"{swing} swing labels, doc lists {len(swing_fw)} and {len(swing_engine)}")
    return errors


def check_arm_sound_probe(root: Path, fw: bytes) -> list[str]:
    errors: list[str] = []
    src = (root / WATCH_RS).read_text(encoding="utf-8")
    watch = parse_watch(src)
    size = int(_search(src, r"pub const WATCH\s*:\s*\[\(u32, &str\); (\d+)\]", "WATCH size")[1])
    if len(watch) != size:
        errors.append(f"parsed {len(watch)} of {size} WATCH entries")
    by_label = {label: pc for pc, label in watch}
    refs = branch_sources(fw, {pc for pc, lbl in watch if lbl in REFERENCED | {BRANCH_TARGET}})
    consts = {n: _const(src, n) for n in ("KIND_WORD", "KIND_BYTE", "INFO_FLAG")}
    capture = parse_capture_pcs(src)

    def offset(site: int, load: bool, byte: bool, name: str, label: str) -> int | None:
        """Check the access at `site` against const `name`; return its data register."""
        a = access(_word(fw, site))
        add = base_add(fw, site, a[2]) if a else None
        if not a or a[:2] != (load, byte) or add is None or add + a[4] != consts[name]:
            errors.append(f"{label} at {site:#010x}: not the {name} access {consts[name]:#x}")
            return None
        return a[3]

    for pc, label in watch:
        try:
            if label in PUSH_FIRST:
                if not pushes_lr(_word(fw, pc)):
                    errors.append(f"{label} at {pc:#010x}: does not start by pushing lr")
            elif label in REFERENCED:
                if not refs[pc] or not any(pushes_lr(_word(fw, pc + 4 * i)) for i in range(3)):
                    errors.append(f"{label} at {pc:#010x}: not a referenced function entry")
            elif label == BRANCH_TARGET:
                if not refs[pc]:
                    errors.append(f"{label} at {pc:#010x}: no branch targets it")
            elif label.startswith(CALLER_PREFIX):
                w = _word(fw, pc)
                bl = (w >> 24) & 0xF == 0xB
                if not bl or branch_target(w, pc) != by_label.get(CORE_SELECT):
                    errors.append(f"{label} at {pc:#010x}: not a BL to core select")
            elif label == INFO_COPY:
                offset(pc, False, True, "INFO_FLAG", label)
            elif label == KIND_WRITE:
                stored = offset(pc, False, False, "KIND_WORD", label)
                loaded = offset(pc - 8, True, True, "KIND_BYTE", label)
                if stored is not None and loaded is not None and stored != loaded:
                    errors.append(f"{label}: stores r{stored}, loaded r{loaded}")
            elif label in RETURNS:
                start = by_label.get(RETURNS[label])
                if start is None or pc not in capture:
                    errors.append(f"{label}: no entry in WATCH or not in CAPTURE_PCS")
                    continue
                exits = [a for a in range(start, pc + 4, 4) if returns(_word(fw, a))]
                if exits != [pc]:
                    errors.append(f"{label}: returns in the span {[hex(x) for x in exits]}")
            else:
                errors.append(f"WATCH {label!r}: no check for this label")
        except ValueError as e:
            errors.append(f"{label}: {e}")

    if len(capture) != len(RETURNS) or set(capture) != {by_label.get(r) for r in RETURNS}:
        errors.append("CAPTURE_PCS are not the WATCH return sites")
    if by_label.get(DISPATCH) != _word(fw, MANAGER_VTABLE):
        errors.append("MANAGER_VTABLE[0] is not the WATCH loader dispatch")
    return errors


def check_raw_bits_and_style_probe(
    root: Path, fw: bytes, params: dict[str, tuple[int, int]]
) -> list[str]:
    errors = [f"{b}: {p}" for b, problems in check_firmware(fw).items() for p in problems]
    raw_src = (root / RAW_RS).read_text(encoding="utf-8")
    style = (root / STYLE_RS).read_text(encoding="utf-8")
    chain = chain_fields()

    def width(name: str) -> int | None:
        if name not in params:
            errors.append(f"arm-edit-params.csv missing {name}")
            return None
        return params[name][0] + EXTRA_BITS.get(name, 0)

    fields = parse_raw_fields(raw_src)
    if sorted(f[0] for f in fields) != sorted(RAW_FIELD_MAP):
        errors.append(f"raw_bits.rs: FIELDS keys {[f[0] for f in fields]}")
    for key, block, off, bits in fields:
        name = RAW_FIELD_MAP.get(key)
        if name is None:
            continue
        if bits != width(name):
            errors.append(f"raw_bits.rs {key}: width={bits} differs from the CSV")
        want = chain.get(name)
        if want is None or (block, off) != want[:2]:
            errors.append(f"raw_bits.rs {key}: {block} +{off}, chain has {want}")

    # the row the raw_bits doc comment cites
    row = int(_search(_doc_text(raw_src), r"\(row (\d+)\)", "cited CSV row")[1])
    if params.get("Edt_Syn_kSmpTimbre", (0, -1))[1] != row:
        errors.append(f"raw_bits.rs cites row {row} for kSmpTimbre")

    for name in ("SOUND_BASE", "SOUND_STRIDE"):
        a, b = _const(raw_src, name), _const(style, name)
        if a != b:
            errors.append(f"sample_style_probe.rs {name}={b} != raw_bits.rs {name}={a}")

    fn = _search(style, r"fn raw_sample_fields\(.*?\n\}", "raw_sample_fields")[0]
    bits = int(_search(fn, r"read_bits\((\d+)\)", "sample read")[1])
    offs = _search(fn, r"\(read\((\d+)\), read\((\d+)\)\)", "sample offsets")
    octave = _search(style, r"fn raw_octave\(.*?\n\}", "raw_octave")[0]
    oct_off = int(_search(octave, r"\* i \+ (\d+)\)", "octave offset")[1])
    oct_bits = int(_search(octave, r"read_bits\((\d+)\)", "octave read")[1])
    for name, off, got in (
        ("Edt_Syn_kSmpDynamic", int(offs[1]), bits),
        ("Edt_Syn_kSmpTimbre", int(offs[2]), bits),
        ("Edt_Syn_kOctaveShift", oct_off, oct_bits),
    ):
        if got != width(name):
            errors.append(f"sample_style_probe.rs {name}: reads {got} bits, differs from the CSV")
        want = chain.get(name)
        if want is None or off != want[1]:
            errors.append(f"sample_style_probe.rs {name}: +{off}, chain has {want}")
    return errors


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--firmware", type=Path, help="Path to OS v1.66 bank0_CODE.bin")
    ap.add_argument("--csv", type=Path, help="Path to docs/research/arm-edit-params.csv")
    ap.add_argument("--root", type=Path, default=ROOT, help="Repository root")
    args = ap.parse_args(argv)

    fw_path = args.firmware or args.root / DEFAULT_FW
    csv_path = args.csv or args.root / DEFAULT_CSV
    for label, path, explicit in (
        ("--firmware", fw_path, args.firmware),
        ("--csv", csv_path, args.csv),
    ):
        if path.is_file():
            continue
        if explicit is not None:
            print(f"ERROR: {label} not found: {path}", file=sys.stderr)
            return 2
        print(f"SKIP: input absent ({path})")
        return 1 if os.environ.get("NS4_REQUIRE_IMAGES", "").strip() == "1" else 0

    fw = fw_path.read_bytes()
    errors = [
        *check_sync_divisions(args.root, fw),
        *check_arm_sound_probe(args.root, fw),
        *check_raw_bits_and_style_probe(args.root, fw, load_csv(csv_path)),
    ]
    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1

    print("OK: SyncDivisionSel and DELAY_SYNC_BEATS against the ratio table")
    print("OK: watch.rs WATCH addresses, object offsets and return sites")
    print("OK: raw_bits.rs FIELDS and sample_style_probe.rs reads")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
