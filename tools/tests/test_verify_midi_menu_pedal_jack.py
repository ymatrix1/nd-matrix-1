"""Unit tests for `tools/verify_midi_menu_pedal_jack.py`."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
if str(TOOLS) not in sys.path:
    sys.path.insert(0, str(TOOLS))

import testskip  # noqa: E402
import verify_midi_menu_pedal_jack as v  # noqa: E402


def _build_synthetic_image() -> tuple[bytes, int]:
    """Build a minimal synthetic image placing the three string tables at their expected VAs."""
    base_va = 0xC02B6500
    size = 0xC02C3200 - base_va
    buf = bytearray(size)
    cursor = 0xC02B6600 - base_va

    def write_table(table_va: int, strings: tuple[str, ...]) -> None:
        nonlocal cursor
        off = table_va - base_va
        for i, s in enumerate(strings):
            raw = s.encode("ascii") + b"\x00"
            buf[cursor : cursor + len(raw)] = raw
            struct.pack_into("<I", buf, off + 4 * i, base_va + cursor)
            cursor += len(raw)

    write_table(v.MIDI_MODE_TABLE_VA, v.EXPECTED_MIDI_MODES)
    write_table(v.CONTROL_PEDAL_TABLE_VA, v.EXPECTED_CONTROL_PEDALS)
    write_table(v.SWELL_PEDAL_TABLE_VA, v.EXPECTED_SWELL_PEDALS)
    return bytes(buf), base_va


def test_edit_params_match_expected_os_v166_defaults() -> None:
    assert v.verify_edit_params() == []
    params = v.load_edit_params()
    # Regression guard: OS v1.66 FilterCtrl defaults to 3 (Send & Receive), not 0 (Off).
    assert params["Edt_Sys_kMIDIFilterCtrl"] == (0, 3, 3)
    assert params["Edt_Sys_kMIDIFilterCC_obsolete"] == (0, 3, 0)


def test_midi_menu_defaults_match_firmware_table() -> None:
    assert v.verify_midi_menu_defaults() == []


def test_rust_menu_orders_match_the_firmware_tables(tmp_path: Path) -> None:
    assert v.verify_rust_menu_orders() == []
    swapped = v.PEDAL_JACK_RS.read_text(encoding="utf-8").replace(
        "    RolandEv7,\n    YamahaFc7,\n", "    YamahaFc7,\n    RolandEv7,\n", 1
    )
    path = tmp_path / "pedal_jack.rs"
    path.write_text(swapped, encoding="utf-8")
    assert v.verify_rust_menu_orders(pedal_jack=path)


def test_pedal_jack_laws_stay_within_documented_bounds() -> None:
    sp2_err, gain_err, errors = v.verify_pedal_jack_laws()
    assert errors == []
    assert sp2_err <= 1.0
    assert gain_err <= 2.0


def test_code_tables_synthetic() -> None:
    img, base_va = _build_synthetic_image()
    assert v.verify_code_tables(img, base_va=base_va) == []


def test_code_tables_real_v166_if_present() -> None:
    candidates = [
        v.DEFAULT_CODE,
        Path(r"C:\dev\nord-stage-4-emulator\target\fw_unpacked\bank0_CODE.bin"),
    ]
    code_path = next((p for p in candidates if p.is_file()), None)
    if code_path is None:
        testskip.skip("local OS v1.66 bank0_CODE.bin absent")
    code = code_path.read_bytes()
    assert len(code) == v.V166_IMAGE_LEN
    assert v.verify_code_tables(code) == []
