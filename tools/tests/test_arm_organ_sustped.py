import arm_organ_sustped as aos

PROGRAM = bytes(48 + 820)


def test_patch_sets_the_layer_bits_and_nothing_else():
    out = aos.patch(PROGRAM, (1, 0))
    assert sum(bin(b).count("1") for b in out) == 1
    assert out[93 + 20] == 0x80
    assert aos.patch(PROGRAM, (0, 1))[93 + 51] == 0x80


def test_verdict_wants_the_hold_only_with_the_layer_a_bit():
    assert aos.verdict((1, 0), (1, 0), 0, 75)
    assert not aos.verdict((1, 0), (1, 0), 75, 0)
    assert aos.verdict((0, 1), (0, 1), 75, 0)
    assert not aos.verdict((0, 0), (0, 0), 0, 75)
    assert not aos.verdict((0, 0), (1, 0), 75, 0)
