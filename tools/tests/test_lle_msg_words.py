"""Synthetic loader streams only (no firmware)."""

import struct

import lle_msg_words as w
import ns4_dsp_ldr as ldr
import ns4_dsp_raw as raw


def block(kind: int, address: int, count: int, payload: bytes = b"") -> bytes:
    header = bytearray(struct.pack("<4I", kind, address, count, 0))
    header[3] = ldr.header_checksum(bytes(header))
    return bytes(header) + payload


def ldr_image() -> bytes:
    out = b""
    for base, l2 in ((0x2800_0000, 0x2000_4000), (0x2880_0000, 0x2008_0000)):
        out += block(ldr.SECTION, 0, 0)
        out += block(ldr.DATA, base + 4 * 0x100, 8, bytes(8))
        out += block(ldr.ZERO, base + 4 * 0x200, 16)
        out += block(ldr.ZERO, l2, 8)
        out += block(ldr.FINAL, 0, 0)
    return out


def raw_image() -> bytes:
    out = bytes(raw.KERNEL_BYTES)
    out += struct.pack("<3I", raw.DATA, 2, 0x92000) + bytes(8)
    out += struct.pack("<3I", raw.ZERO, 4, 0x93000)
    return out


def test_ldr_words_map_through_the_system_address_of_the_core(tmp_path):
    (tmp_path / "dsp_image_0_FX.bin").write_bytes(ldr_image())
    internal, l2 = w.spans_for(tmp_path, "fx2")
    words = {0x100, 0x101, 0x102, 0x200, 0x203, 0x204, 0x2000_4000 >> 2, 0x2008_0004 >> 2}
    assert w.outside(words, internal, l2) == [0x102, 0x204]


def test_raw_blocks_carry_dm_words(tmp_path):
    (tmp_path / "dsp_image_3_SY1SY2.bin").write_bytes(raw_image())
    spans = w.spans_for(tmp_path, "sy")
    assert w.outside({0x92000, 0x92001, 0x92002, 0x93003}, *spans) == [0x92002]


def test_pair_words_split_into_internal_external_and_commands():
    words = {0x92000, 0x0400_0145, 0x0800_0080, 0x9000_0000, 0xA000_0000}
    assert w.split_pair_words(words) == (
        {0x92000},
        {0x0400_0145, 0x0800_0080},
        {0x9000_0000, 0xA000_0000},
    )
    assert w.checked("sy", words) == {0x92000}
    assert w.checked("pno1", words) == words  # path 2 words carry no opcode


def test_message_lines_give_the_word():
    assert w.message_words("--msg 3:0x10=0x7\n--msg 0:0x8000000=0x8000\n") == [0x10, 0x800_0000]


def test_main_exit_codes_and_matrix(tmp_path, capsys):
    images = tmp_path / "images"
    images.mkdir()
    for name, _ in w.NODES.values():
        (images / name).write_bytes(raw_image() if "SY1" in name or "SMP" in name else ldr_image())
    msgs = tmp_path / "msgs"
    msgs.mkdir()
    args = ["--images", str(images), "--matrix", str(msgs)]
    assert w.main(args) == 2
    (msgs / "fx1.msgs").write_text("--msg 0:0x100=0x1\n")
    assert w.main(args) == 0
    assert "words\\image" in capsys.readouterr().out
    (msgs / "sy.msgs").write_text("--msg 0:0x1=0x1\n")
    assert w.main(args) == 1
