import struct

import organ_pipe_weights as opw
import pytest


def _word(x: float) -> str:
    return f"0x{struct.unpack('>I', struct.pack('>f', x))[0]:08x}"


def test_the_last_word_wins_and_is_read_in_drawbar_steps():
    lines = [
        f"--msg 0:0x957e0={_word(1.0)}",
        f"--msg 0:0x957e0={_word(256 * opw.STEP)}",
        f"--msg 0:0x9583a={_word(62 * opw.STEP)}",
        "not a message",
    ]
    words = opw.last_words(lines)
    assert opw.bank_weights(words) == {2: pytest.approx(256.0)}
    assert opw.bank_weights(words, 1) == {0: pytest.approx(62.0)}


def test_usage(capsys):
    assert opw.main([]) == 2
    assert "pno1.msgs" in capsys.readouterr().out
