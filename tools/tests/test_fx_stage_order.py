"""Tests of tools/fx_stage_order.py: post parsing and chain walking (synthetic records)."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import fx_stage_order as so  # noqa: E402

AMP, COMP, DELAY = 0xB64A2, 0xB64AA, 0xB64B2


def posts() -> str:
    rows = ["pass dm_addr word2 value"]
    # heads are written delay first: the order comes from the links, not from the write order
    for fn_at, fn, state, nxt in (
        (DELAY, 0x1206B0, 0xC1DDC, 0xB62CE),
        (COMP, 0x120630, 0xB01B0, DELAY),
        (AMP, 0x1231CF, 0xC1AD6, COMP),
    ):
        link = nxt if nxt == 0xB62CE else nxt + so.DISPATCH
        for off, word in enumerate((fn, 0xC0470, state, link)):
            rows.append(f"63 0x{fn_at + off:X} {word:08X} 0.0")
    return "\n".join(rows) + "\n"


def test_posted_words_keeps_the_last_value_and_skips_the_header():
    words = so.posted_words("pass dm_addr word2 value\n0 0xB63EE 1 x\n5 0xB63EE 2 y\nshort\n")
    assert words == {0xB63EE: 2}


def test_chain_follows_the_links_from_the_head():
    (bus, stages), = so.chains(so.posted_words(posts()))  # fmt: skip
    assert bus == 0xC0470
    assert so.describe(stages) == "AMP_EQ[c1ad6] -> COMP[b01b0] -> DELAY[c1ddc]"


def test_a_looping_link_ends_the_walk():
    words = {AMP: 0x1231CF, AMP + 3: AMP + so.DISPATCH, COMP: 0x120630, COMP + 3: AMP + 0x20}
    (_, stages), = so.chains(words)  # fmt: skip
    assert [fn for fn, _ in stages] == [0x120630, 0x1231CF]


def test_main_prints_each_core_and_reports_a_missing_file(tmp_path, capsys):
    (tmp_path / "run_fx1_posts.txt").write_text(posts())
    assert so.main([str(tmp_path / "run")]) == 0
    out = capsys.readouterr().out
    assert "fx1 bus 0xc0470: AMP_EQ[c1ad6] -> COMP[b01b0] -> DELAY[c1ddc]" in out
    assert "fx2: no run_fx2_posts.txt" in out


def test_flat_script_holds_the_last_word_of_each_address(tmp_path):
    posts = "pass dm_addr word2 value\n0 0xB0168 00000001 x\n3 0xB0168 00000002 x\n"
    assert so.flat_script(so.posted_words(posts)) == "0 0xb0168 0x00000002\n"
    (tmp_path / "p_fx1_posts.txt").write_text(posts)
    assert so.main([str(tmp_path / "p"), "--script", str(tmp_path / "s")]) == 0
    assert (tmp_path / "s").read_text() == "0 0xb0168 0x00000002\n"
