"""Tests for tools/verify_plugin_tools_provenance.py.

The Rust sources, firmware image and CSV of these tests are made up: invented divisions,
addresses, offsets and widths.
"""

from __future__ import annotations

import struct
from pathlib import Path

import pytest
import testskip
import verify_plugin_tools_provenance as v

BASE = v.CODE_BASE
IMAGE_SIZE = 0x8000
VTABLE, RATIOS = BASE + 0x80, 0x100
KIND_WORD, KIND_BYTE, INFO_FLAG = 0x2024, 0x3010, 0x3044

LABELS = [
    *sorted(v.PUSH_FIRST),
    *sorted(v.REFERENCED),
    v.BRANCH_TARGET,
    v.INFO_COPY,
    v.KIND_WRITE,
    *(f"{v.CALLER_PREFIX} {i}" for i in range(3)),
    *v.RETURNS,
]
AT = {label: BASE + 0x1000 + 0x100 * i for i, label in enumerate(LABELS)}
for _ret, _entry in v.RETURNS.items():
    AT[_ret] = AT[_entry] + 0x40

FIELDS = {  # key -> (block, offset, CSV width)
    "raw.pstick_enable": ("L", 11, 3),
    "raw.pitch_stick_range": ("L", 14, 5),
    "raw.kb_hold_layer": ("L", 40, 2),
    "raw.smp_dynamic": ("S", 60, 3),
    "raw.smp_timbre": ("S", 90, 2),
}
OCTAVE = ("L", 23, 6)


def _push() -> int:
    return 0xE92D0000 | 1 << 14 | 1 << 4  # STMDB sp!, {r4, lr}


def _pop() -> int:
    return 0xE8BD0000 | 1 << 15 | 1 << 4  # LDMIA sp!, {r4, pc}


def _branch(pc: int, target: int, link: bool) -> int:
    return (0xEB000000 if link else 0xEA000000) | ((target - pc - 8) >> 2) & 0xFFFFFF


def _add(rd: int, rn: int, value: int) -> int:
    return 0xE2800000 | rn << 16 | rd << 12 | 10 << 8 | value >> 12  # ADD rd, rn, #value


def _mem(load: bool, byte: bool, rd: int, rn: int, off: int) -> int:
    return 0xE5800000 | load << 20 | byte << 22 | rn << 16 | rd << 12 | off


def _image() -> bytearray:
    buf = bytearray(IMAGE_SIZE)

    def put(addr: int, word: int) -> None:
        struct.pack_into("<I", buf, addr - BASE, word)

    struct.pack_into("<3f", buf, RATIOS, 0.25, 0.3, 1 / 12)
    for label in v.PUSH_FIRST:
        put(AT[label], _push())
    for i, label in enumerate(sorted(v.REFERENCED)):
        put(AT[label] + 4, _push())
        put(BASE + 0x200 + 4 * i, _branch(BASE + 0x200 + 4 * i, AT[label], True))
    put(BASE + 0x240, _branch(BASE + 0x240, AT[v.BRANCH_TARGET], False))
    put(VTABLE, AT[v.DISPATCH])
    for i in range(3):
        pc = AT[f"{v.CALLER_PREFIX} {i}"]
        put(pc, _branch(pc, AT[v.CORE_SELECT], True))
    info = AT[v.INFO_COPY]
    put(info - 16, _add(9, 8, 0x3000))
    put(info, _mem(False, True, 2, 9, INFO_FLAG - 0x3000))
    kind = AT[v.KIND_WRITE]
    put(kind - 24, _add(9, 8, 0x3000))
    put(kind - 20, _add(10, 8, 0x2000))
    put(kind - 8, _mem(True, True, 2, 9, KIND_BYTE - 0x3000))
    put(kind, _mem(False, False, 2, 10, KIND_WORD - 0x2000))
    for ret in v.RETURNS:
        put(AT[ret], _pop())
    return buf


def _sources(root: Path) -> None:
    returns = ", ".join(hex(AT[r]) for r in v.RETURNS)
    watch = "".join(f'    ({AT[label]:#x}, "{label}"),\n' for label in LABELS)
    fields = "".join(
        f"    (\"{k}\", '{b}', {o}, {w + v.EXTRA_BITS.get(v.RAW_FIELD_MAP[k], 0)}, false),\n"
        for k, (b, o, w) in FIELDS.items()
    )
    names = "".join(f'    #[name = "{n}"]\n    X{i},\n' for i, n in enumerate(("1/4", "1/4 S")))
    files = {
        v.FX_RS: "/// the entries hold `0.3` whole notes vs `9/7` placeholders\n"
        'pub enum SyncDivisionSel {\n    #[name = "Use Division"]\n    Off,\n'
        f'{names}    #[name = "1/8 T"]\n    Y,\n}}\n',
        v.TABLES_RS: "pub const DELAY_SYNC_BEATS: [f32; 3] = [\n    1.0,\n    9.0 / 7.0,\n"
        "    1.0 / 3.0,\n];\n",
        v.WATCH_RS: f"pub const WATCH: [(u32, &str); {len(LABELS)}] = [\n{watch}];\n"
        f"pub const KIND_WORD: u32 = {KIND_WORD:#x};\n"
        f"pub const KIND_BYTE: u32 = {KIND_BYTE:#x};\n"
        f"pub const INFO_FLAG: u32 = {INFO_FLAG:#x};\n"
        f"pub const CAPTURE_PCS: [u32; 2] = [{returns}];\n",
        v.RAW_RS: "const SOUND_BASE: usize = 800;\nconst SOUND_STRIDE: usize = 96;\n"
        f"/// one bit (row 7)\nconst FIELDS: [F; 5] = [\n{fields}];\n",
        v.STYLE_RS: "const SOUND_BASE: usize = 800;\nconst SOUND_STRIDE: usize = 96;\n"
        "fn raw_sample_fields() {\n    r.read_bits(3);\n    (read(60), read(90))\n}\n"
        "fn raw_octave() {\n    r.set_bit_pos(8 + 9 * i + 23);\n    r.read_bits(6);\n}\n",
    }
    for rel, text in files.items():
        (root / rel).parent.mkdir(parents=True, exist_ok=True)
        (root / rel).write_text(text, encoding="utf-8")
    widths = {v.RAW_FIELD_MAP[k]: f[2] for k, f in FIELDS.items()}
    widths["Edt_Syn_kOctaveShift"] = OCTAVE[2]
    rows = ["index,name,w70;w74;w78"]
    for i, (name, w) in enumerate(widths.items()):
        rows.append(f"{7 if name == 'Edt_Syn_kSmpTimbre' else 100 + i},{name},1;{w};0")
    (root / "params.csv").write_text("\n".join(rows) + "\n", encoding="utf-8")


@pytest.fixture
def made_up(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    chain = {v.RAW_FIELD_MAP[k]: f for k, f in FIELDS.items()}
    chain["Edt_Syn_kOctaveShift"] = OCTAVE
    monkeypatch.setattr(v, "MANAGER_VTABLE", VTABLE)
    monkeypatch.setattr(v, "RATIO_BITS_OFF", RATIOS)
    monkeypatch.setattr(v, "chain_fields", lambda: chain)
    monkeypatch.setattr(v, "check_firmware", lambda _fw: {})
    _sources(tmp_path)
    (tmp_path / "fw.bin").write_bytes(_image())
    return tmp_path


def _run(root: Path) -> int:
    return v.main(
        [
            "--root",
            str(root),
            "--firmware",
            str(root / "fw.bin"),
            "--csv",
            str(root / "params.csv"),
        ]
    )


def _mutate(root: Path, rel: str, old: str, new: str) -> str:
    p = root / rel
    src = p.read_text(encoding="utf-8")
    assert old in src, (rel, old)
    p.write_text(src.replace(old, new, 1), encoding="utf-8")
    return src


def test_made_up_inputs_pass(made_up: Path) -> None:
    assert _run(made_up) == 0


def test_every_watch_address_shifted_by_one_instruction_fails(made_up: Path) -> None:
    for label in LABELS:
        for step in (-4, 4):
            entry = f'({AT[label]:#x}, "{label}")'
            original = _mutate(made_up, v.WATCH_RS, entry, f'({AT[label] + step:#x}, "{label}")')
            assert _run(made_up) == 1, (label, step)
            (made_up / v.WATCH_RS).write_text(original, encoding="utf-8")


@pytest.mark.parametrize(
    ("rel", "old", "new"),
    [
        (v.TABLES_RS, "    1.0,", "    3.0,"),
        (v.TABLES_RS, "9.0 / 7.0", "8.0 / 7.0"),
        (v.FX_RS, '"1/8 T"', '"1/8"'),
        (v.FX_RS, "`0.3`", "`0.31`"),
        (v.WATCH_RS, f"{KIND_WORD:#x}", f"{KIND_WORD + 0x1000:#x}"),
        (v.WATCH_RS, f"{KIND_BYTE:#x}", f"{KIND_BYTE + 0x1000:#x}"),
        (v.WATCH_RS, f"{INFO_FLAG:#x}", f"{INFO_FLAG + 1:#x}"),
        (v.RAW_RS, "'L', 11,", "'L', 99,"),
        (v.RAW_RS, "'L', 14, 5", "'L', 14, 4"),
        (v.RAW_RS, "(row 7)", "(row 8)"),
        (v.STYLE_RS, "read_bits(3)", "read_bits(2)"),
        (v.STYLE_RS, "read_bits(6)", "read_bits(5)"),
        (v.STYLE_RS, "read(60)", "read(61)"),
        (v.STYLE_RS, "+ 23)", "+ 24)"),
        (v.STYLE_RS, "800", "808"),
    ],
)
def test_mutated_source_value_fails(made_up: Path, rel: str, old: str, new: str) -> None:
    _mutate(made_up, rel, old, new)
    assert _run(made_up) == 1


def test_a_second_return_in_a_captured_function_fails(made_up: Path) -> None:
    ret = next(iter(v.RETURNS))
    image = _image()
    struct.pack_into("<I", image, AT[ret] - 8 - BASE, _pop())
    (made_up / "fw.bin").write_bytes(image)
    assert _run(made_up) == 1


def test_absent_default_input_skips_and_fails_only_when_images_are_required(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    monkeypatch.delenv("NS4_REQUIRE_IMAGES", raising=False)
    assert v.main(["--root", str(tmp_path)]) == 0
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert v.main(["--root", str(tmp_path)]) == 1


def test_missing_explicit_input_exits_2(made_up: Path) -> None:
    assert v.main(["--firmware", str(made_up / "nope.bin")]) == 2
    assert v.main(["--firmware", str(made_up / "fw.bin"), "--csv", str(made_up / "nope")]) == 2


def test_local_firmware() -> None:
    if not (v.ROOT / v.DEFAULT_FW).is_file():
        testskip.skip("no v1.66 bank0_CODE.bin")
    assert v.main([]) == 0
