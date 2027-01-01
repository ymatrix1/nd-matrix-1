from pathlib import Path

import lle_organ_sustped as los


def test_passes_reads_the_pass_of_each_message():
    lines = ["--msg 0:0xb2f26=0x0", "--msg 4510:0x954ee=0x1", "other"]
    assert los.passes(lines) == [0, 4510]


def test_the_burst_and_the_verdict():
    at = [4500] * 127 + [8000] * 6
    early = los.largest_burst(at, los.KEY_UP_PASSES)
    late = los.largest_burst(at, los.PEDAL_UP_PASSES)
    assert (early, late) == (127, 6)
    assert los.verdict(0, early, late) and not los.verdict(1, early, late)
    assert los.verdict(1, late, early) and not los.verdict(0, late, early)


def test_the_script_presses_the_pedal_before_the_key_is_lifted():
    args = los.command(Path("run"), Path("w"), Path("m"))
    assert f"{los.PEDAL_DOWN}:64:127" in args and f"{los.KEY_UP}:60" in args
    assert los.NOTE_ON < los.PEDAL_DOWN < los.KEY_UP < los.PEDAL_UP < los.END


def test_a_world_links_the_dsp_images_and_copies_the_arm_images(tmp_path):
    images = tmp_path / "img"
    (images / "PNO").mkdir(parents=True)
    (images / "arm").mkdir()
    (images / "arm/bank0_CODE.bin").write_bytes(b"x")
    (images / "arm/eeprom.bin").write_bytes(b"old")
    los.build_world(tmp_path / "w", images)
    assert (tmp_path / "w/PNO").is_symlink()
    assert (tmp_path / "w/arm/bank0_CODE.bin").read_bytes() == b"x"
    assert not (tmp_path / "w/arm/eeprom.bin").exists()
