import re
from pathlib import Path

import arm_vibrato_types as avt
import ns4_inspect
import pytest

PROGRAM = bytes(48 + 820)

ROOT = Path(__file__).resolve().parents[2]


def organ(data: bytes) -> dict:
    return ns4_inspect.decode_organ_payload(data[93:228])


def test_patched_fields_are_the_ones_the_inspector_reads():
    got = organ(avt.patch_types(PROGRAM, (4, 1, 3)))["vibrato"]
    assert (got["type"], got["vox_type"], got["farfisa_type"]) == ("V3", "V2", 3)


def test_patch_touches_only_the_seven_type_bits():
    out = avt.patch_types(bytes([0xFF]) * len(PROGRAM), (0, 0, 0))
    cleared = sum(8 - bin(b).count("1") for b in out)
    assert cleared == 7
    assert len(out) == len(PROGRAM)


def test_value_that_does_not_fit_is_refused():
    with pytest.raises(ValueError, match="does not fit"):
        avt.patch_types(PROGRAM, (0, 4, 0))


def test_rust_vox_and_farfisa_bits_are_the_ones_the_arm_recall_checks() -> None:
    # the run of `arm_vibrato_types.py` shows the firmware holds what is patched at `FIELDS`
    src = (ROOT / "crates/nord-core/src/cbin/organ_vibrato_types.rs").read_text(encoding="utf-8")
    bits = tuple(
        int(re.search(rf"const {name}: usize = (\d+);", src).group(1))
        for name in ("VOX_BIT", "FARFISA_BIT")
    )
    assert bits == (avt.FIELDS[1][0], avt.FIELDS[2][0])
