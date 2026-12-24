import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import fx_synth_cab_chain as m  # noqa: E402


def test_the_script_stubs_the_slots_and_kicks_every_eighth_pass_in_order():
    s = m.build_script("0 0xc1aa3 0x00123491\n", (m.CAB_SLOT,), 20)
    rows = [ln.split() for ln in s.split("\n") if ln]
    assert [int(r[0]) for r in rows] == sorted(int(r[0]) for r in rows)
    assert m.words_of(s)[m.CAB_SLOT] == m.NULL_STUB, "the stub is written after the program's word"
    assert [int(r[0]) for r in rows if int(r[1], 16) == m.cab.CTL1] == [1, 9, 17]
    assert m.words_of(s)[m.cab.CHAIN_LINK] == m.cab.CHAIN_HEAD


def test_the_variants_remove_the_cabinet_then_the_whole_amp():
    assert m.VARIANTS == {
        "installed": (),
        "no_cabinet": (m.CAB_SLOT,),
        "no_amp": (m.DRIVE_SLOT, m.CAB_SLOT),
    }


def test_left_of_and_rms_read_a_float_stereo_wav():
    data = struct.pack("<4f", 0.5, 9.0, -0.5, 9.0)
    wav = b"RIFF....WAVEfmt data" + struct.pack("<I", len(data)) + data
    assert m.left_of(wav) == [0.5, -0.5]
    assert abs(m.rms_db([0.5, -0.5]) - (-6.0206)) < 1e-3
