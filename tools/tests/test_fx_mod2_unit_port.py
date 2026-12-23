"""Tests of the comparison rules of `tools/fx_mod2_unit_port.py` (synthetic words only)."""

from __future__ import annotations

import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import arm_edit_capture as cap
import fx_mod2_unit_port as uw
import pytest


def word(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def row(**over: int) -> dict[int, int]:
    """A context of zeros with the offsets `m5` (= -5) .. given as `pN` / `mN` keywords."""
    out = {o: 0 for o in uw.OFFSETS}
    for key, value in over.items():
        out[int(key[1:]) * (-1 if key[0] == "m" else 1)] = value
    return out


def test_organ_differences_skip_pointers_unread_and_law_words() -> None:
    piano = row(p28=1, m5=0xB1C12, p35=word(1.0), m16=word(2.0))
    organ = row(p28=2, m5=0xB0486, p35=0, m16=word(4.0))
    assert uw.organ_differences(0, organ, piano) == [-16, 35]
    assert uw.organ_differences(2, organ, piano) == [28, 35], "-16 is a FLANG law word"
    assert uw.organ_differences(10, piano, piano) == []


def test_synth_violations_follow_the_firmware_units() -> None:
    fw_piano = row(m5=word(1.0), m4=word(3.0), m16=word(5.0))
    fw_synth = row(m5=word(1.5), m4=word(3.0), m16=word(9.0))
    piano = row(m5=word(1.0), m4=word(3.0), m16=word(5.0))
    good = row(m5=word(1.5), m4=word(3.0), m16=word(10.0))
    assert uw.synth_violations(2, fw_piano, fw_synth, piano, good) == []
    # a word of its own not ported, a shared word changed, a law word not doubled
    bad = row(m5=word(1.0), m4=word(4.0), m16=word(5.0))
    assert uw.synth_violations(2, fw_piano, fw_synth, piano, bad) == [-16, -5, -4]


def test_smoother_states_variation_and_block_words_are_not_compared() -> None:
    fw = row()
    moved = row(m27=1, m26=1, p9=2)
    assert uw.synth_violations(4, fw, fw, row(), moved) == []
    assert uw.synth_violations(3, fw, fw, row(), row(m3=1)) == []


def test_doubled_is_the_float_word_of_twice_the_value() -> None:
    assert uw.doubled(word(-100.0)) == word(-200.0)
    assert uw.doubled(word(-0.0)) == word(-0.0)


def test_install_text_becomes_a_context_by_offset() -> None:
    i1, words = uw.parse_install("pc 0x123798 i1 0xb2040\n0xb203b 0x00000007\n")
    assert (i1, words) == (0xB2040, {0xB203B: 7})
    assert uw.context((i1, words)) == {-5: 7}


def test_law_errors_compare_only_the_doubled_words() -> None:
    captured = {(2, "Amt", -16): {10: word(8.0)}, (2, "Amt", -32): {10: word(1.0)}}
    asked = []

    def port(ty: int, rate: int, amount: int) -> dict[int, int]:
        asked.append((ty, rate, amount))
        return {-16: word(6.0)}

    count, worst = uw.law_errors(captured, port)
    assert (count, asked) == (1, [(2, uw.RATE, 10)])
    assert abs(worst - 0.25) < 1e-6


def test_dense_values_group_by_type_parameter_and_offset(tmp_path: Path) -> None:
    path = tmp_path / "dense.csv"
    path.write_text(
        "type,id,stage,value,dm_word,word\n"
        "2,Edt_Effects_kFx2Type,type,2,0xb0244,0x1\n"
        "2,Edt_Effects_2Amt,param,3,0xb023c,0x5\n"
        "2,Edt_Effects_kFx2Rate,param,4,0xb023c,0x6\n"
    )
    got = uw.dense_values(path, uw.BASES["piano"])
    assert got == {(2, "Amt", -16): {3: 5}, (2, "Rate", -16): {4: 6}}


def test_the_phaser_table_is_read_at_the_pointer_of_each_side() -> None:
    image = bytes(4 * 4) + struct.pack(f"<{uw.PHAS_WORDS}I", *range(uw.PHAS_WORDS))
    words = {0x100 + uw.PHAS_POINTER: 0x500}
    words.update({0x500 + k: k for k in range(uw.PHAS_WORDS)})
    assert uw.table_matches(image, 4, (0x100, words))
    words[0x500] = 9
    assert not uw.table_matches(image, 4, (0x100, words))


def test_pointer_range() -> None:
    assert uw.is_pointer(0xB1C12) and uw.is_pointer(0xE3D81)
    assert not uw.is_pointer(word(1.0)) and not uw.is_pointer(0x3200)


def test_switch_words_drop_noise_and_reject_a_faulted_call() -> None:
    fields = cap.ae.Message.__dataclass_fields__
    message = cap.ae.Message(**{f: 1 for f in fields})
    noise = {(message.chip, message.core, message.path, message.dm_word)}
    assert uw.switch_words(lambda _: ([message], [], ""), 3, set(), "t") == {1: 1}
    assert uw.switch_words(lambda _: ([message], [], ""), 3, noise, "t") == {}
    with pytest.raises(RuntimeError, match="t value 3: fault"):
        uw.switch_words(lambda _: ([message], [], "fault"), 3, set(), "t")


def test_a_nan_null_fails_whatever_comes_after() -> None:
    worst = uw.worse(-100.0, float("nan"))
    assert worst == float("inf")
    assert uw.worse(worst, -120.0) == float("inf")
    assert uw.worse(-100.0, -60.0) == -60.0
