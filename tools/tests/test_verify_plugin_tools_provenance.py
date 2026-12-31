from __future__ import annotations

import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import verify_plugin_tools_provenance as v  # noqa: E402

FW_SIZE = 0x2C_0000
BASE = v.CODE_BASE


def _put_u32(buf: bytearray, addr: int, val: int) -> None:
    struct.pack_into("<I", buf, addr - BASE, val)


def _encode_bl(pc: int, target: int) -> int:
    diff = (target - (pc + 8)) >> 2
    return 0xEB00_0000 | (diff & 0x00FF_FFFF)


def _make_synthetic_fw() -> bytearray:
    buf = bytearray(FW_SIZE)
    # DIVISION table at 0x2B9800 (128 u32 covering 0..=16)
    for i in range(128):
        struct.pack_into("<I", buf, v.DIVISION_OFF + i * 4, min(16, i * 17 // 128))
    # RATIO_BITS table at 0x2B9A00 (17 f32 matching EXPECTED_BEATS order)
    beats = list(v.EXPECTED_BEATS.values())
    for i, b in enumerate(beats):
        struct.pack_into("<f", buf, v.RATIO_BITS_OFF + i * 4, b / 4.0)

    # WATCH prologues
    watch_pcs = {
        0xC00B_64D8,
        0xC006_CCBC,
        0xC008_5630,
        0xC00B_C7AC,
        0xC009_4EA0,
        0xC009_6264,
        0xC00B_A74C,
        0xC00B_A1F8,
        0xC00B_A99C,
        0xC00A_AA58,
        0xC00B_6948,
        0xC00A_9274,
        0xC00B_C8AC,
        0xC00A_1EB4,
    }
    for pc in watch_pcs:
        _put_u32(buf, pc, 0xE92D_4FF0)

    # MANAGER_VTABLE[0] -> loader dispatch
    _put_u32(buf, v.MANAGER_VTABLE, 0xC00C_0444)

    # 3 BL select callers -> 0xC00A_AA58
    for pc in (0xC00B_B4D4, 0xC00B_B610, 0xC011_FDF8):
        _put_u32(buf, pc, _encode_bl(pc, 0xC00A_AA58))

    # Offset instructions
    _put_u32(buf, 0xC00B_8784, 0xE5C4_1F0E)
    _put_u32(buf, 0xC00B_8990, 0xE5D4_3EA2)
    _put_u32(buf, 0xC00B_8998, 0xE586_3424)

    # Unique epilogues
    _put_u32(buf, 0xC009_642C, 0xE8BD_8FF0)
    _put_u32(buf, 0xC009_5004, 0xE8BD_8FF0)

    # Field name strings
    pos = 0x1000
    for s in (b"kPStickEnable", b"kPitchStickRange", b"kSmpDynamic", b"kSmpTimbre"):
        buf[pos : pos + len(s)] = s
        pos += 32

    return buf


def _make_synthetic_csv(path: Path) -> None:
    rows = [
        "index,id,domain,name,min,max,default,w70;w74;w78",
        "304,0xf5,0x11,Edt_Syn_kOctaveShift,-6,6,0,1;4;0",
        "305,0xf6,0x11,Edt_Syn_kPStickEnable,0,1,1,1;1;0",
        "306,0xf7,0x11,Edt_Syn_kPitchStickRange,0,9,1,1;4;0",
        "326,0xfc,0x11,Edt_Syn_kKbdHoldEnableLayer,0,1,1,1;1;0",
        "361,0x14b,0x12,Edt_Syn_kSmpDynamic,0,3,0,1;2;0",
        "384,0x14c,0x12,Edt_Syn_kSmpTimbre,0,1,0,1;1;0",
    ]
    path.write_text("\n".join(rows) + "\n", encoding="utf-8")


def _stage_sources(tmp: Path) -> None:
    for rel in (
        "crates/nord-plugin/src/fx_sharing_params.rs",
        "crates/nord-tools/src/bin/arm_sound_probe/watch.rs",
        "crates/nord-tools/src/synth_usage/raw_bits.rs",
        "crates/nord-tools/src/bin/sample_style_probe.rs",
    ):
        dst = tmp / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text((ROOT / rel).read_text(encoding="utf-8"), encoding="utf-8")


def test_synthetic_fixture_passes(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    fw = tmp_path / "bank0_CODE.bin"
    fw.write_bytes(_make_synthetic_fw())
    csv_p = tmp_path / "arm-edit-params.csv"
    _make_synthetic_csv(csv_p)

    rc = v.main(["--root", str(tmp_path), "--firmware", str(fw), "--csv", str(csv_p)])
    assert rc == 0


def test_skip_when_default_firmware_absent(tmp_path: Path) -> None:
    rc = v.main(["--root", str(tmp_path)])
    assert rc == 0


def test_exit_2_when_explicit_flags_missing(tmp_path: Path) -> None:
    assert v.main(["--root", str(tmp_path), "--firmware", str(tmp_path / "nope.bin")]) == 2
    fw = tmp_path / "bank0_CODE.bin"
    fw.write_bytes(_make_synthetic_fw())
    assert (
        v.main(
            [
                "--root",
                str(tmp_path),
                "--firmware",
                str(fw),
                "--csv",
                str(tmp_path / "nope.csv"),
            ]
        )
        == 2
    )


def test_negative_mutation_ratio_bits(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    fw = _make_synthetic_fw()
    struct.pack_into("<f", fw, v.RATIO_BITS_OFF + 4 * 4, 0.99)
    errs = v.check_sync_divisions(tmp_path, bytes(fw))
    assert errs


def test_negative_mutation_sync_division_order(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    p = tmp_path / "crates/nord-plugin/src/fx_sharing_params.rs"
    txt = p.read_text(encoding="utf-8")
    swapped = (
        txt.replace('"1/2"', '"__TMP__"', 1)
        .replace('"1/4"', '"1/2"', 1)
        .replace('"__TMP__"', '"1/4"', 1)
    )
    p.write_text(swapped, encoding="utf-8")
    fw = _make_synthetic_fw()
    assert v.check_sync_divisions(tmp_path, bytes(fw))


def test_negative_mutation_bl_target(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    fw = _make_synthetic_fw()
    _put_u32(fw, 0xC00B_B4D4, _encode_bl(0xC00B_B4D4, 0xC00A_AA5C))
    errs = v.check_arm_sound_probe(tmp_path, bytes(fw))
    assert any("BL target" in e for e in errs)


def test_negative_mutation_extra_epilogue(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    fw = _make_synthetic_fw()
    _put_u32(fw, 0xC009_6300, 0xE12F_FF1E)
    errs = v.check_arm_sound_probe(tmp_path, bytes(fw))
    assert any("single epilogue" in e for e in errs)


def test_negative_mutation_kind_offset(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    p = tmp_path / "crates/nord-tools/src/bin/arm_sound_probe/watch.rs"
    p.write_text(p.read_text(encoding="utf-8").replace("0x6424", "0x6428"), encoding="utf-8")
    fw = _make_synthetic_fw()
    errs = v.check_arm_sound_probe(tmp_path, bytes(fw))
    assert any("KIND_WORD" in e for e in errs)


def test_negative_mutation_raw_bits_width(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    p = tmp_path / "crates/nord-tools/src/synth_usage/raw_bits.rs"
    p.write_text(
        p.read_text(encoding="utf-8").replace(
            "(\"raw.pitch_stick_range\", 'L', 67, 4, false)",
            "(\"raw.pitch_stick_range\", 'L', 67, 5, false)",
        ),
        encoding="utf-8",
    )
    csv_p = tmp_path / "arm-edit-params.csv"
    _make_synthetic_csv(csv_p)
    errs = v.check_raw_bits_and_style_probe(
        tmp_path, bytes(_make_synthetic_fw()), v.load_csv_widths(csv_p)
    )
    assert any("raw.pitch_stick_range" in e for e in errs)


def test_negative_mutation_sound_base_mismatch(tmp_path: Path) -> None:
    _stage_sources(tmp_path)
    p = tmp_path / "crates/nord-tools/src/bin/sample_style_probe.rs"
    p.write_text(p.read_text(encoding="utf-8").replace("1472", "1480"), encoding="utf-8")
    csv_p = tmp_path / "arm-edit-params.csv"
    _make_synthetic_csv(csv_p)
    errs = v.check_raw_bits_and_style_probe(
        tmp_path, bytes(_make_synthetic_fw()), v.load_csv_widths(csv_p)
    )
    assert any("SOUND_BASE" in e for e in errs)
