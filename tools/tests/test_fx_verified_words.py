"""Tests for `tools/fx_verified_words.py` (synthetic images and logs only)."""

from __future__ import annotations

import struct

import fx_verified_words as vw


def test_image_rows_read_the_row_words_and_the_swapped_clip_immediate() -> None:
    image = bytearray(4 * 0xC2000 + 0x10)
    struct.pack_into("<I", image, 4 * (vw.DELAY_CTX + 0x24), 0x3FC00000)
    struct.pack_into("<2H", image, vw.CLIP_AT, 0x3F7F, 0xBE77)
    rows = {name: value for name, _, value in vw.image_rows(bytes(image))}
    assert rows["delay_ratio_hi"] == "0x3FC00000"
    assert rows["master_clip"] == "0x3F7FBE77"
    assert rows["drive_table_a_fnv"].startswith("0x")


def test_fnv1a64_of_nothing_is_the_offset_basis() -> None:
    assert vw.fnv1a64(b"") == 0xCBF29CE484222325


def test_script_and_log_parsers_keep_the_captured_text() -> None:
    script = "".join(f"0 {vw.CLEAN_CTX - 0x11 + k:#x} 0x4040000{k}\n" for k in range(4))
    assert vw.script_rows(script)[1] == ("clean_g1_scale", "boot", "0x40400001")
    analog = "unit 0 c[1]=0.5\nunit 3 c[25]=0.9\nunit 4 c[1]=0.25\n"
    assert [r[2] for r in vw.analog_rows(analog)] == ["0.5", "0.25", "0.9"]
    space = "unit 0 type 11: delays [[1], [2]], g 0.700/-0.700, wet/dry 1.0/0.0, x\n"
    assert vw.space_rows(space) == [("space_wet_1", "arm", "1.0"), ("space_dry_1", "arm", "0.0")]


def test_leslie_rows_expand_the_stereo_pairs() -> None:
    drive = "id,dm_word\nEdt_OrgCom_kEffectsLeslieDrv,0xb2f2d\n"
    rows = vw.leslie_rows("{'0xb2f8a': 1.0}", drive)
    assert [r[2] for r in rows] == ["0x000B2F8A", "0x000B2F2D", "0x000B2F2E"]


def test_amp_rows_keep_only_cases_with_both_sets_and_render_is_csv() -> None:
    words = [*range(0xB060B, 0xB0610), *range(0xB0614, 0xB0619)]
    log = "case 0:\n" + "".join(f"  DM {a:#x} = 0x3f800000 (1)\n" for a in words) + "case 1:\n"
    rows = vw.amp_rows(log)
    digest = f"0x{vw.fnv1a64(struct.pack('<10I', *[0x3F800000] * 10)):016X}"
    assert rows == [("amp_iir_fnv", "arm", digest)]
    assert vw.render(rows) == f"name,source,value\namp_iir_fnv,arm,{digest}\n"


def test_code_rows_read_the_tables_and_the_reverb_names() -> None:
    code = bytearray(vw.Q_AT + 4 * 128)
    struct.pack_into("<I", code, vw.Q_AT + 4, 0x3F000000)
    struct.pack_into("<I", code, vw.RATIO_AT, 7)
    for i in range(vw.NAMES):
        struct.pack_into("<I", code, vw.NAMES_AT + 4 * i, vw.CODE_BASE + 0x100)
    code[0x100:0x105] = b"Hall\0"
    rows = {name: value for name, _, value in vw.code_rows(bytes(code))}
    assert rows["q_1"] == "0x3F000000"
    ratios = struct.pack("<17I", 7, *[0] * 16)
    assert rows["sync_ratio_fnv"] == f"0x{vw.fnv1a64(ratios):016X}"
    assert rows["reverb_name_14"] == "Hall"


def test_dsp_rows_hash_the_tables_and_take_the_ladder_step() -> None:
    core1 = bytearray(4 * (vw.VIBE_ROW + 3))
    struct.pack_into("<I", core1, 4 * vw.VIBE_ROW, 5)
    core2 = bytes(4 * (vw.MOD2_TABLES[1][1] + vw.MOD2_TABLES[1][2]))
    pno2 = bytearray(4 * (vw.LADDER + 354))
    struct.pack_into("<354f", pno2, 4 * vw.LADDER, *([1.0] * 353 + [10.0]))
    rows = {name: value for name, _, value in vw.dsp_rows(bytes(core1), core2, bytes(pno2))}
    assert rows["vibe_image_0"] == "0x00000005"
    assert rows["ladder_step_db"] == f"{20 / 353:.7f}"
    assert rows["mod2_table_phas_fnv"] == f"0x{vw.fnv1a64(bytes(4 * 258)):016X}"


def test_vibe_boot_rows_keep_only_the_words_the_script_sends() -> None:
    script = f"0 {vw.VIBE_STATE[4] - 26:#x} 0x3f800000\n"
    assert vw.vibe_boot_rows(script) == [("vibe_piano_gain", "boot", "0x3F800000")]


def test_log_rows_read_the_tool_outputs() -> None:
    rows = vw.log_rows(
        "unit 0 type 1: 480 frames\n",
        "type 0: step 0x10, right offset 0x20\nshape 0x30\n",
        "calls   10: weight   50\ncalls 1100: weight 99\n",
        "mode 0: record 1 step 3\nmode 1: record 1 step 4\n[0, 1, 24] ticks later\n",
        "taps of 2 block\n",
    )
    assert {name: value for name, _, value in rows} == {
        "flam_frames_0_1": "480",
        "vibe_step_0": "0x10",
        "vibe_offset_0": "0x20",
        "vibe_shape": "0x30",
        "fade_organ_step": "5",
        "fade_full": "99",
        "fade_pru_step": "3",
        "pru_time_pole": "4",
        "fade_spacing_ticks": "24",
        "delay_loop_blocks": "2",
    }


def test_ring_rows_give_each_word_with_its_address() -> None:
    pno1 = bytearray(4 * 0xE3598)
    struct.pack_into("<I", pno1, 4 * 0xE3582, 9)
    rows = {name: value for name, _, value in vw.ring_rows(bytes(pno1))}
    assert rows["leslie_ring_len_0"] == "0x00000009"
    assert rows["leslie_ring_len_0_at"] == "0x000E3582"


def test_run_rows_read_the_pump_steps_and_the_block_counts() -> None:
    calls = "A-PAN of organ : 4 blocks\nA-PAN of piano : 8\nA-PAN of synth : 2\n"
    rows = vw.run_rows("R1 0xa step/pass 12.0\n", calls)
    assert rows == [
        ("pump_step_a", "lle", "12"),
        ("blocks_organ", "boot", "4"),
        ("blocks_piano", "boot", "8"),
        ("blocks_synth", "boot", "2"),
    ]
