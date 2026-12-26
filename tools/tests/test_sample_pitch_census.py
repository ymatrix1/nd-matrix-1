"""`tools/sample_pitch_census.py`: parsing of the LLE run and the comparison, on synthetic text."""

from pathlib import Path

import sample_pitch_census as spc


def probe_line(addr: int, words: list[int]) -> str:
    last = " ".join(f"{w:08x}" for w in words)
    return f"probe sy:0x{addr:x}+{len(words)}: peak 0.0, first non-zero tick 1, last [{last}]"


def test_the_zone_word_address_follows_the_pair_block_lanes():
    assert [spc.word_address(v) for v in range(3)] == [0x921A6, 0x921A7, 0x921BC]
    assert spc.probes()[0] == "sy:0x9354a:8"
    assert "sy:0x92465:1" in spc.probes()


def test_a_sounding_voice_needs_a_zone_word_an_entry_and_a_step():
    out = "\n".join(
        [
            probe_line(spc.TABLE, [0x062C, 0x0C58, 0, 0, 0, 0, 0, 0]),
            probe_line(spc.STEP, [0x0200_0000]),
            probe_line(spc.STEP + spc.STEP_STRIDE, [0]),
        ]
    )
    msgs = "\n".join(
        [
            "--msg 0:0x921a6=0x3d4ccccd",
            "--msg 9:0x921a6=0x3c748500",
            "--msg 9:0x921a7=0x3c672980",
            "--msg 9:0x921a6=0x3d4ccccd",
        ]
    )
    assert spc.zone_words(msgs) == {0: 0x3C748500, 1: 0x3C672980}
    # voice 1 has no step yet
    assert spc.lle_voices(out, msgs) == [
        {"voice": 0, "entry": 0x062C, "word": 0x3C748500, "step43": 1.0}
    ]


def voice(word: int, root: int, step43: float, index: int = 0) -> dict:
    return {"voice": index, "word": word, "root": root, "rate": spc.SY_RATE, "step43": step43}


ZONES = [{"word": 7, "root": 60, "rate": spc.SY_RATE}, {"word": 8, "root": 72, "rate": spc.SY_RATE}]


def test_the_sounding_pitch_is_the_zone_root_plus_the_step():
    assert spc.pitch(voice(7, 60, 2.0), ZONES[0]) == 72.0


def test_voices_on_different_zones_are_compared_by_the_note_they_sound():
    native = [{"voices": [voice(7, 60, 2.0)]}]  # note 72 on the zone of 60
    got = spc.compare(native, [voice(8, 72, 1.0)], ZONES)  # note 72 on the zone of 72
    assert got["voices"] == [{"voice": 0, "cents": 0.0, "zone": False}]
    assert (got["lle"], got["native"], got["unknown"]) == (1, 1, 0)


def test_a_native_voice_on_the_same_zone_is_preferred_and_unknown_words_are_counted():
    native = [{"voices": [voice(7, 60, 1.0)]}, {"voices": [voice(8, 72, 1.0)]}]
    got = spc.compare(native, [voice(7, 60, 2.0), voice(99, 60, 1.0, 1)], ZONES)
    assert got["voices"] == [{"voice": 0, "cents": -1200.0, "zone": True}]
    assert got["unknown"] == 1
    assert spc.compare([], [voice(7, 60, 1.0)], ZONES)["voices"] == []


def test_the_run_names_the_sample_the_note_and_every_probe():
    cmd = spc.command(Path("bin"), Path("img"), "s.nsmp4", 60, 64, Path("m"))
    assert cmd[0] == "bin" and "2000:60:64" in cmd and "s.nsmp4" in cmd
    assert cmd.count("--probe") == len(spc.probes())


def test_the_image_dir_links_the_images_and_writes_its_own_eeprom(tmp_path, monkeypatch):
    base = tmp_path / "base"
    (base / "arm").mkdir(parents=True)
    (base / "SY").mkdir()
    (base / "arm" / "bank0_CODE.bin").write_bytes(b"code")
    (base / "arm" / "eeprom.bin").write_bytes(b"old")
    program = tmp_path / "p.ns4p"
    program.write_bytes(b"prog")
    monkeypatch.setattr(spc.mpe, "make_image", lambda e, p, n: e + p + n.encode())
    out = spc.image_dir(base, tmp_path / "out", program)
    assert (out / "SY").is_symlink() and (out / "arm" / "bank0_CODE.bin").is_symlink()
    assert (out / "arm" / "eeprom.bin").read_bytes() == b"oldprogp"
    assert (base / "arm" / "eeprom.bin").read_bytes() == b"old"


def test_the_summary_counts_each_side_with_and_without_unison():
    def row(unison, cents, zone, unknown=0):
        side = {
            "unknown": unknown,
            "unmatched": unknown,
            "extra": 3 * unknown,
            "voices": [{"voice": 0, "cents": cents, "zone": zone}],
        }
        return {"unison": unison, "default": side, "fw": side}

    got = spc.summarize([row(0, 0.01, True), row(0, -4.0, False), row(1, 0.0, True, 2)])
    assert "errors 0 of 3 rows" in got
    assert "fw      plain  voices 2 within_0.02c 1 same_zone 1 over_1c 1" in got
    assert "fw      unison voices 1 within_0.02c 1 same_zone 1 over_1c 0" in got
    assert "words of no zone: plain 0, unison 2" in got
    assert "LLE voices with no native voice: default 2, fw 2" in got
    assert got.endswith("native voices with no LLE voice: default 6, fw 6")
    assert spc.summarize([{"error": "x"}]).startswith("errors 1 of 1 rows")


def test_an_lle_voice_with_no_native_voice_is_counted():
    got = spc.compare([], [voice(7, 60, 1.0)], ZONES)
    assert (got["unmatched"], got["unknown"], got["voices"]) == (1, 0, [])
    assert spc.compare([{"voices": [voice(7, 60, 1.0)]}], [], ZONES)["unmatched"] == 0


def test_one_native_voice_never_answers_for_two_lle_voices():
    lost = spc.compare(
        [{"voices": [voice(7, 60, 1.0)]}], [voice(7, 60, 1.0), voice(7, 60, 1.0, 1)], ZONES
    )
    assert (len(lost["voices"]), lost["unmatched"]) == (1, 1)
    native = [{"voices": [voice(7, 60, 1.0), voice(7, 60, 2.0)]}]
    both = spc.compare(native, [voice(7, 60, 1.0), voice(7, 60, 1.0, 1)], ZONES)
    assert [v["cents"] for v in both["voices"]] == [0.0, 1200.0]


def test_a_native_voice_with_no_lle_voice_is_counted():
    native = [{"voices": [voice(7, 60, 1.0)]}, {"voices": [voice(8, 72, 1.0)]}]
    assert spc.compare(native, [voice(7, 60, 1.0)], ZONES)["extra"] == 1
    assert spc.compare(native, [], ZONES)["extra"] == 2
    assert spc.compare(native, [voice(99, 60, 1.0)], ZONES)["extra"] == 2


def test_the_kernel_word_gives_the_kernel_and_is_compared_on_the_pair():
    assert f"sy:0x{spc.KERNEL:x}:1" in spc.probes()
    out = "\n".join(
        [
            probe_line(spc.TABLE, [0x062C]),
            probe_line(spc.STEP, [0x0200_0000]),
            probe_line(spc.KERNEL, [spc.KERNEL_BASE + 3 * spc.KERNEL_SIZE]),
        ]
    )
    (got,) = spc.lle_voices(out, "--msg 9:0x921a6=0x7")
    assert got["kernel"] == 3
    native = [{"voices": [voice(7, 60, 1.0) | {"kernel": 3}]}]
    assert spc.compare(native, [got], ZONES)["voices"][0]["kernel"] is True
    native = [{"voices": [voice(7, 60, 1.0) | {"kernel": 2}]}]
    row = {"unison": 0, "default": spc.compare(native, [got], ZONES)}
    row["fw"] = row["default"]
    assert "same_kernel 0 of 1" in spc.summarize([row])
