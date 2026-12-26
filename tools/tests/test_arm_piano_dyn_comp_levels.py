import struct
from types import SimpleNamespace as W

import arm_piano_dyn_comp_levels as dc


def test_setting_byte_and_level_words():
    assert [dc.core_byte(s) for s in range(4)] == [1, 2, 3, 4]
    half = struct.unpack("<I", struct.pack("<f", 0.5))[0]
    assert dc.q23(half) == 1 << 22
    writes = [
        W(record=-1, field=dc.LEVEL_WORDS[0], word=half),
        W(record=3, field=dc.LEVEL_WORDS[0], word=half),
        W(record=-1, field=0, word=half),
    ]
    assert dc.levels(writes) == [1 << 22]
