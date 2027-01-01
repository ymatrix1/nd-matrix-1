"""Tests for `tools/verify_sharc_w21_provenance.py`.

The unit tests use made-up Rust constants, header excerpts, addresses and register names. The
last test runs the verifier against an installed CCES and Windows SDK and skips without them.
"""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import testskip  # noqa: E402
import verify_sharc_w21_provenance as w21  # noqa: E402

MEMORY_RS = "crates/nord-sharc/src/core/memory.rs"
DMA_RS = "crates/nord-sharc/src/core/periph/dma.rs"
DAG_RS = "crates/nord-sharc/src/core/dag_modes.rs"
REGS_RS = "crates/nord-sharc/src/visa/regs.rs"
WIN_RS = "crates/nord-sharc/src/runner/rt_sched/windows.rs"

# made-up register offsets: four bytes apart from 0x40 on, in the order of the field map
OFFSETS = {name: 0x40 + 4 * i for i, name in enumerate(w21.DMA_FIELD_MAP)}
NW_BLOCKS = [(0x2100, 0x21FF), (0x2300, 0x23FF), (0x2500, 0x25FF), (0x2700, 0x27FF)]
SW_BLOCKS = [(0x4100, 0x41FF), (0x4300, 0x43FF), (0x4500, 0x45FF), (0x4700, 0x47FF)]
NAMES = [[f"N{6 + g}_{i}" for i in range(16)] for g in range(2)]

SOURCES = {
    MEMORY_RS: """
pub(super) const SRAM_WORDS: std::ops::Range<u32> = 0x2100..0x3000;
pub(super) const SHORT_WORDS: std::ops::Range<u32> = 0x4000..0x5000;
pub(super) const MODE1_SSE: u32 = 1 << 3;
""",
    DMA_RS: "".join(
        f"const {name}: u32 = 1 << {bit};\n"
        for name, bit in (("EN", 4), ("WNR", 5), ("TWAIT", 6), ("TWOD", 7), ("IRQDONE", 8))
    )
    + "pub fn read(&self, off: u32) -> u32 {\n    match off {\n"
    + "".join(f"        {at:#x} => self.{name},\n" for name, at in OFFSETS.items())
    + "        _ => 0,\n    }\n}\n",
    DAG_RS: """
const MODE1_BDCST9: u32 = 1 << 9;
const MODE1_BDCST1: u32 = 1 << 10;
const CB7S: u32 = 1 << 11;
const CB15S: u32 = 1 << 12;
""",
    REGS_RS: "".join(
        f"const SYS{6 + g}: [&str; 16] = [{', '.join(chr(34) + n + chr(34) for n in names)}];\n"
        for g, names in enumerate(NAMES)
    ),
    WIN_RS: "".join(
        f"pub const {name}: u32 = {100 + i};\n" for i, name in enumerate(w21.WIN_CONSTS)
    ),
}


def _segments(kind: str, blocks: list[tuple[int, int]]) -> str:
    return "".join(
        f'<memory-segment core="P1" name="L1 {kind} Block {i}" start="{a:#x}" end="{b:#x}"/>\n'
        for i, (a, b) in enumerate(blocks)
    )


def _core(bits: dict[str, tuple[str, int]], univ: bool) -> str:
    text = "".join(
        f'<register name="{name}" bit-position="{bit}" bit-size="1" parent="{parent}"/>\n'
        for name, (parent, bit) in bits.items()
    )
    if univ:
        text += "".join(
            f'<register name="{n}" type="REG_TYPE_UNIV" index="{0x60 + 16 * g + i:#04x}"/>\n'
            for g, names in enumerate(NAMES)
            for i, n in enumerate(names)
        )
    return f"<core>\n{text}</core>\n"


def make_fixture(tmp_path: Path) -> tuple[Path, Path, Path]:
    root, cces, winsdk = tmp_path / "repo", tmp_path / "cces", tmp_path / "winsdk"
    common = {
        "MODE1.SSE": ("MODE1", 3),
        "MODE1.BDCST9": ("MODE1", 9),
        "MODE1.BDCST1": ("MODE1", 10),
    }
    fields = "".join(
        f"    uint32_t {c};\n"
        if i
        else f"    uint8_t RESERVED0[{min(OFFSETS.values())}];\n    uint32_t {c};\n"
        for i, c in enumerate(w21.DMA_FIELD_MAP.values())
    )
    files = {root / rel: text for rel, text in SOURCES.items()}
    files |= {
        cces / "System/ArchDef/ADSP-21489-memory.xml": (
            '<memory><range start="0x2000" end="0x2FFF" width="32"/>'
            '<range start="0x4000" end="0x4FFF" width="16"/></memory>'
        ),
        cces / "System/ArchDef/ADSP-21571-memory.xml": (
            f"<memory>\n{_segments('32-bit (NW)', NW_BLOCKS)}"
            f"{_segments('16-bit (SW)', SW_BLOCKS)}</memory>"
        ),
        cces / "System/ArchDef/ADSP-214xx-core.xml": _core(
            common | {"CB7Sx": ("STKYX", 11), "CB15Sx": ("STKYX", 12)}, univ=True
        ),
        cces / "System/ArchDef/ADSP-215xx-core.xml": _core(
            common | {"STKYX.CB7S": ("STKYX", 11), "STKYX.CB15S": ("STKYX", 12)}, univ=False
        ),
        cces / w21.DMA_DEVICE_H: (
            f"typedef struct _ADI_DMA_TypeDef {{\n{fields}}} ADI_DMA_TypeDef;\n"
        ),
        cces / w21.DMA_DEF_H: "".join(
            f"#define {macro} {bit}\n" for bit, (_, macro) in enumerate(w21.DMA_BIT_CONSTS, start=4)
        ),
        winsdk / "um/WinBase.h": "".join(
            f"#define {name} {100 + i}\n" for i, name in enumerate(w21.WIN_CONSTS[:-1])
        )
        + f"#define {w21.WIN_CONSTS[-1]} MADE_UP_ALIAS\n",
        winsdk / "um/winnt.h": f"#define MADE_UP_ALIAS {99 + len(w21.WIN_CONSTS)}\n",
    }
    for path, text in files.items():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return root, cces, winsdk


@pytest.fixture
def synth(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> list[str]:
    monkeypatch.setattr(w21, "NW_WINDOW", (0x2000, 0x2FFF))
    monkeypatch.setattr(w21, "SW_WINDOW", (0x4000, 0x4FFF))
    for name in ("NS4_CCES", "NS4_WINSDK", "NS4_REQUIRE_IMAGES"):
        monkeypatch.delenv(name, raising=False)
    root, cces, winsdk = make_fixture(tmp_path)
    return ["--root", str(root), "--cces", str(cces), "--winsdk", str(winsdk)]


def test_passes_on_made_up_matching_fixture(
    synth: list[str], capsys: pytest.CaptureFixture[str]
) -> None:
    assert w21.main(synth) == 0, capsys.readouterr().err
    assert "2 source group(s)" in capsys.readouterr().out


@pytest.mark.parametrize(
    ("rel", "old", "new"),
    [
        (MEMORY_RS, "1 << 3;", "1 << 4;"),
        (MEMORY_RS, "0x2100..", "0x2000.."),
        (MEMORY_RS, "0x2100..", "0x2101.."),
        (MEMORY_RS, "..0x3000", "..0x3001"),
        (MEMORY_RS, "0x4000..", "0x4100.."),
        (DMA_RS, "0x40 => self.nxt", "0x41 => self.nxt"),
        (DMA_RS, "TWAIT: u32 = 1 << 6", "TWAIT: u32 = 1 << 5"),
        (DMA_RS, "IRQDONE: u32 = 1 << 8", "IRQDONE: u32 = 1 << 9"),
        (DAG_RS, "1 << 11", "1 << 13"),
        (DAG_RS, "1 << 10", "1 << 13"),
        (REGS_RS, '"N7_3"', '"OTHER"'),
        (WIN_RS, "= 101;", "= 111;"),
        (WIN_RS, "= 104;", "= 114;"),
    ],
)
def test_a_changed_rust_value_fails(
    synth: list[str], capsys: pytest.CaptureFixture[str], rel: str, old: str, new: str
) -> None:
    path = Path(synth[1]) / rel
    text = path.read_text(encoding="utf-8")
    assert text.count(old) == 1, old
    path.write_text(text.replace(old, new), encoding="utf-8")
    assert w21.main(synth) == 1
    assert "DIFF:" in capsys.readouterr().err


def test_a_named_path_without_files_exits_2(
    synth: list[str], monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    missing = str(tmp_path / "does_not_exist")
    assert w21.main([*synth, "--cces", missing]) == 2
    assert w21.main([*synth, "--winsdk", missing]) == 2
    monkeypatch.setenv("NS4_CCES", missing)
    assert w21.main(["--root", synth[1]]) == 2


def test_absent_default_sources_skip_unless_required(
    synth: list[str],
    monkeypatch: pytest.MonkeyPatch,
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.setattr(w21, "DEFAULT_CCES", tmp_path / "no_cces")
    monkeypatch.setattr(w21, "DEFAULT_WINSDK", tmp_path / "no_winsdk")
    monkeypatch.delenv("ProgramFiles(x86)", raising=False)
    only_root = synth[:2]
    assert w21.main(only_root) == 0
    assert capsys.readouterr().out.count("SKIPPED") == 2
    monkeypatch.setenv("NS4_REQUIRE_IMAGES", "1")
    assert w21.main(only_root) == 1
    # one source present is not enough
    assert w21.main([*only_root, "--cces", synth[3]]) == 1


def test_environment_variables_name_the_sources(
    synth: list[str], monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setenv("NS4_CCES", synth[3])
    monkeypatch.setenv("NS4_WINSDK", synth[5])
    assert w21.main(synth[:2]) == 0, capsys.readouterr().err


def test_the_installed_headers_agree_with_the_rust_source() -> None:
    cces = w21.named(None, "NS4_CCES") or w21.DEFAULT_CCES
    winsdk = w21.named(None, "NS4_WINSDK") or w21.find_default_winsdk()
    if not (w21.has_cces(cces) and w21.has_winsdk(winsdk)):
        testskip.skip("no CCES 2.12.1 (NS4_CCES) or Windows SDK (NS4_WINSDK) headers")
    assert w21.main([]) == 0
