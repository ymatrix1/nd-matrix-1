from types import SimpleNamespace

import arm_pstick_route as pr


def test_patch_organ_flips_one_bit():
    blank = bytes(868)
    on = pr.patch_organ(blank, 1)
    assert [i for i in range(len(on) * 8) if on[i // 8] >> (7 - i % 8) & 1] == [pr.ORGAN_BIT]
    assert pr.patch_organ(on, 0) == blank


def test_followers_ignores_the_idle_words():
    message = lambda a, w: SimpleNamespace(dm_word=a, word2=w)  # noqa: E731
    sent = [message(1, 5), message(1, 6), message(2, 7)]
    assert pr.followers(sent, {(2, 7)}) == 1
