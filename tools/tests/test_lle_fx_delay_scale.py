"""Pure helpers of `lle_fx_delay_scale` (the runs need local firmware images)."""

import struct

import lle_fx_delay_scale as scale
import pytest


def test_a_word_written_once_and_one_held() -> None:
    once = scale.Word("a", (0x10, 0x11), 0.5)
    assert scale.poke_spec("fx1", once) == "fx1:10:3f000000:100,fx1:11:3f000000:100"
    held = scale.Word("b", (0x10,), 1.0, every=50)
    assert scale.poke_spec("pno1", held, ticks=200) == ("pno1:10:3f800000:100,pno1:10:3f800000:150")


def test_the_meter_peak_reads_only_the_four_meter_words() -> None:
    def hexf(v: float) -> str:
        return struct.pack(">f", v).hex()

    words = [hexf(9.0)] * 16
    words[7:11] = [hexf(0.25), hexf(-0.5), hexf(0.125), "7fc00000"]
    trace = f"0 dm fx1 0x100: {' '.join(words)}\nnot a trace line\n"
    assert scale.meter_peak(trace, 0x100) == 0.5
    assert scale.meter_peak("", 0x100) == 0.0


def test_wav_samples_and_difference() -> None:
    header = b"RIFF" + bytes(16) + struct.pack("<H", 3) + bytes(14) + b"data" + bytes(4)
    data = header + struct.pack("<2f", 0.5, -0.5)
    assert scale.wav_samples(data) == [0.5, -0.5]
    assert scale.rms_difference([1.0, 1.0], [1.0, -1.0]) == pytest.approx(2**0.5)
    with pytest.raises(ValueError):
        scale.wav_samples(b"RIFF" + bytes(40))


def test_every_unit_names_words_on_both_sides_of_the_delay() -> None:
    assert set(scale.UNITS) == {"synth", "piano", "organ"}
    assert all(len(u.words) >= 2 for u in scale.UNITS.values())
