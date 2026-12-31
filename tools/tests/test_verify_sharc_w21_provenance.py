"""Unit tests and negative mutation tests for `tools/verify_sharc_w21_provenance.py`."""

from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verify_sharc_w21_provenance as w21

SCRIPT = Path(__file__).resolve().parents[1] / "verify_sharc_w21_provenance.py"
REPO = Path(__file__).resolve().parents[2]

SYNTH_MEM214 = """<memory>
  <alias-set>
    <range start="0x80000" end="0xFFFFF" width="32"/>
    <range start="0x100000" end="0x1FFFFF" width="16"/>
  </alias-set>
</memory>
"""

SYNTH_MEM215 = "\n".join(
    [
        "<memory>",
        *[
            f'  <memory-segment core="P1" name="L1 {kind} Block {i}"'
            f' start="{st}" end="{en}" width="{w}"/>'
            for kind, w, i, st, en in [
                ("32-bit (NW)", 32, 0, "0x00090000", "0x00097FFF"),
                ("32-bit (NW)", 32, 1, "0x000B0000", "0x000B7FFF"),
                ("32-bit (NW)", 32, 2, "0x000C0000", "0x000C3FFF"),
                ("32-bit (NW)", 32, 3, "0x000E0000", "0x000E3FFF"),
                ("16-bit (SW)", 16, 0, "0x00120000", "0x0012FFFF"),
                ("16-bit (SW)", 16, 1, "0x00160000", "0x0016FFFF"),
                ("16-bit (SW)", 16, 2, "0x00180000", "0x00187FFF"),
                ("16-bit (SW)", 16, 3, "0x001C0000", "0x001C7FFF"),
            ]
        ],
        "</memory>",
    ]
)

SYNTH_CORE214 = (
    "<core>\n"
    '  <register name="MODE1.SSE" bit-position="14" bit-size="1" parent="MODE1"/>\n'
    '  <register name="MODE1.BDCST9" bit-position="22" bit-size="1" parent="MODE1"/>\n'
    '  <register name="MODE1.BDCST1" bit-position="23" bit-size="1" parent="MODE1"/>\n'
    '  <register name="CB7Sx" bit-position="17" bit-size="1" parent="STKYX"/>\n'
    '  <register name="CB15Sx" bit-position="18" bit-size="1" parent="STKYX"/>\n'
    + "\n".join(
        f'  <register name="{name}" type="REG_TYPE_UNIV" index="{code:#04x}"/>'
        for code, name in [
            (0x60, "FADDR"),
            (0x61, "DADDR"),
            (0x63, "PC"),
            (0x64, "PCSTK"),
            (0x65, "PCSTKP"),
            (0x66, "LADDR"),
            (0x67, "CURLCNTR"),
            (0x68, "LCNTR"),
            (0x69, "EMUCLK"),
            (0x6A, "EMUCLK2"),
            (0x6B, "PX"),
            (0x6E, "TPERIOD"),
            (0x6F, "TCOUNT"),
            (0x70, "USTAT1"),
            (0x71, "USTAT2"),
            (0x72, "MODE1"),
            (0x73, "MMASK"),
            (0x74, "MODE2"),
            (0x75, "FLAGS"),
            (0x76, "ASTATX"),
            (0x77, "ASTATY"),
            (0x78, "STKYX"),
            (0x79, "STKYY"),
            (0x7A, "IRPTL"),
            (0x7B, "IMASK"),
            (0x7C, "IMASKP"),
            (0x7D, "LIRPTL"),
            (0x7E, "USTAT3"),
            (0x7F, "USTAT4"),
        ]
    )
    + "\n</core>\n"
)

SYNTH_CORE215 = """<core>
  <register name="MODE1.SSE" bit-position="14" bit-size="1" parent="MODE1"/>
  <register name="MODE1.BDCST9" bit-position="22" bit-size="1" parent="MODE1"/>
  <register name="MODE1.BDCST1" bit-position="23" bit-size="1" parent="MODE1"/>
  <register name="STKYX.CB7S" bit-position="17" bit-size="1" parent="STKYX"/>
  <register name="STKYX.CB15S" bit-position="18" bit-size="1" parent="STKYX"/>
</core>
"""

SYNTH_DMA_DEVICE_H = """typedef struct _ADI_DMA_TypeDef {
    void *  __IO        DSCPTR_NXT;
    void *  __IO        ADDRSTART;
    __IO     uint32_t   CFG;
    __IO     uint32_t   XCNT;
    __IO     int32_t    XMOD;
    __IO     uint32_t   YCNT;
    __IO     int32_t    YMOD;
    __I __C  uint8_t  RESERVED0[8];
    void *  __IO        DSCPTR_CUR;
    __I __C  uint32_t   DSCPTR_PRV;
    void *  __IO        ADDR_CUR;
    __IO     uint32_t   STAT;
    __I __C  uint32_t   XCNT_CUR;
    __I __C  uint32_t   YCNT_CUR;
    __I __C  uint8_t  RESERVED1[4];
} ADI_DMA_TypeDef;
"""

SYNTH_DMA_DEF_H = """#define BITP_DMA_CFG_EN      0
#define BITP_DMA_CFG_WNR     1
#define BITP_DMA_CFG_TWAIT  15
#define BITP_DMA_CFG_TWOD   26
#define BITP_DMA_STAT_IRQDONE 0
"""

SYNTH_WINBASE_H = """#define NORMAL_PRIORITY_CLASS             0x00000020
#define HIGH_PRIORITY_CLASS               0x00000080
#define THREAD_PRIORITY_NORMAL            0
#define THREAD_PRIORITY_HIGHEST           THREAD_BASE_PRIORITY_MAX
#define THREAD_PRIORITY_TIME_CRITICAL     THREAD_BASE_PRIORITY_LOWRT
"""

SYNTH_WINNT_H = """#define THREAD_BASE_PRIORITY_MAX    2
#define THREAD_BASE_PRIORITY_LOWRT  15
"""


def make_fixture(tmp_path: Path) -> tuple[Path, Path, Path]:
    root = tmp_path / "repo"
    for rel in (
        "crates/nord-sharc/src/core/memory.rs",
        "crates/nord-sharc/src/core/periph/dma.rs",
        "crates/nord-sharc/src/core/dag_modes.rs",
        "crates/nord-sharc/src/visa/regs.rs",
        "crates/nord-sharc/src/runner/rt_sched/windows.rs",
    ):
        dst = root / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / rel, dst)

    cces = tmp_path / "cces"
    (cces / "System/ArchDef").mkdir(parents=True)
    (cces / "SHARC/include/sys").mkdir(parents=True)
    (cces / "System/ArchDef/ADSP-21489-memory.xml").write_text(SYNTH_MEM214, encoding="utf-8")
    (cces / "System/ArchDef/ADSP-21571-memory.xml").write_text(SYNTH_MEM215, encoding="utf-8")
    (cces / "System/ArchDef/ADSP-214xx-core.xml").write_text(SYNTH_CORE214, encoding="utf-8")
    (cces / "System/ArchDef/ADSP-215xx-core.xml").write_text(SYNTH_CORE215, encoding="utf-8")
    (cces / "SHARC/include/sys/ADSP_21571_device.h").write_text(
        SYNTH_DMA_DEVICE_H, encoding="utf-8"
    )
    (cces / "SHARC/include/sys/ADSP_21571.h").write_text(SYNTH_DMA_DEF_H, encoding="utf-8")

    winsdk = tmp_path / "winsdk"
    (winsdk / "um").mkdir(parents=True)
    (winsdk / "um/WinBase.h").write_text(SYNTH_WINBASE_H, encoding="utf-8")
    (winsdk / "um/winnt.h").write_text(SYNTH_WINNT_H, encoding="utf-8")
    return root, cces, winsdk


def run_cli(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(SCRIPT), *args],
        capture_output=True,
        text=True,
        check=False,
    )


def test_passes_on_synthetic_matching_fixture(tmp_path: Path) -> None:
    root, cces, winsdk = make_fixture(tmp_path)
    proc = run_cli("--root", str(root), "--cces", str(cces), "--winsdk", str(winsdk))
    assert proc.returncode == 0, proc.stderr + proc.stdout
    assert "OK:" in proc.stdout


@pytest.mark.parametrize(
    ("rel", "old", "new"),
    [
        (
            "crates/nord-sharc/src/core/memory.rs",
            "const MODE1_SSE: u32 = 1 << 14;",
            "const MODE1_SSE: u32 = 1 << 15;",
        ),
        (
            "crates/nord-sharc/src/core/memory.rs",
            "const SRAM_WORDS: std::ops::Range<u32> = 0x9_0000..0x10_0000;",
            "const SRAM_WORDS: std::ops::Range<u32> = 0xA_0000..0x10_0000;",
        ),
        (
            "crates/nord-sharc/src/core/memory.rs",
            "const SHORT_WORDS: std::ops::Range<u32> = 0x10_0000..0x20_0000;",
            "const SHORT_WORDS: std::ops::Range<u32> = 0x12_0000..0x20_0000;",
        ),
        ("crates/nord-sharc/src/core/periph/dma.rs", "0x30 => self.stat", "0x34 => self.stat"),
        (
            "crates/nord-sharc/src/core/periph/dma.rs",
            "const TWAIT: u32 = 1 << 15;",
            "const TWAIT: u32 = 1 << 14;",
        ),
        (
            "crates/nord-sharc/src/core/dag_modes.rs",
            "const CB7S: u32 = 1 << 17;",
            "const CB7S: u32 = 1 << 19;",
        ),
        (
            "crates/nord-sharc/src/core/dag_modes.rs",
            "const MODE1_BDCST1: u32 = 1 << 23;",
            "const MODE1_BDCST1: u32 = 1 << 21;",
        ),
        ("crates/nord-sharc/src/visa/regs.rs", '"PCSTK"', '"NOT_PCSTK"'),
        (
            "crates/nord-sharc/src/runner/rt_sched/windows.rs",
            "pub const HIGH_PRIORITY_CLASS: u32 = 0x80;",
            "pub const HIGH_PRIORITY_CLASS: u32 = 0x90;",
        ),
        (
            "crates/nord-sharc/src/runner/rt_sched/windows.rs",
            "pub const THREAD_PRIORITY_TIME_CRITICAL: i32 = 15;",
            "pub const THREAD_PRIORITY_TIME_CRITICAL: i32 = 14;",
        ),
    ],
)
def test_negative_mutations_fail(tmp_path: Path, rel: str, old: str, new: str) -> None:
    root, cces, winsdk = make_fixture(tmp_path)
    p = root / rel
    text = p.read_text(encoding="utf-8")
    assert old in text, f"mutation anchor not found in {rel}: {old}"
    p.write_text(text.replace(old, new, 1), encoding="utf-8")
    proc = run_cli("--root", str(root), "--cces", str(cces), "--winsdk", str(winsdk))
    assert proc.returncode == 1, (
        f"expected failure for {rel}: {old} -> {new}, got {proc.returncode}"
    )
    assert "DIFF:" in proc.stderr


def test_missing_explicit_paths_exit_nonzero(tmp_path: Path) -> None:
    root, cces, winsdk = make_fixture(tmp_path)
    missing = tmp_path / "does_not_exist"
    assert (
        run_cli("--root", str(root), "--cces", str(missing), "--winsdk", str(winsdk)).returncode
        == 2
    )
    assert (
        run_cli("--root", str(root), "--cces", str(cces), "--winsdk", str(missing)).returncode == 2
    )


def test_clean_skip_when_default_sources_absent(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(w21, "DEFAULT_CCES", tmp_path / "no_cces")
    monkeypatch.setattr(w21, "DEFAULT_WINSDK_ROOT", tmp_path / "no_winsdk")
    assert w21.main(["--root", str(REPO)]) == 0
