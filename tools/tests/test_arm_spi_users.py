import struct

import arm_spi_users as s
import pytest

PUSH_LR = 0xE92D4010
#: `bic r2, r2, #0x3f000000`
BIC_WDELAY = 0xE3C2243F


def bl(at: int, target: int) -> int:
    return 0xEB000000 | (((target - (at + 8)) // 4) & 0xFFFFFF)


def at(index: int) -> int:
    return s.LOAD_BASE + 4 * index


def image() -> bytes:
    """Constructor at word 0 (loads SPI1 from word 3), format set-up at word 8, user at word 16."""
    w = [0xE1A00000] * 24
    w[0] = PUSH_LR
    w[1] = 0xE59FC000  # ldr ip, [pc, #0] -> word 3
    w[3] = s.SPI1_BASE
    w[8] = PUSH_LR
    w[9] = BIC_WDELAY
    w[10] = 0xE5832054  # str r2, [r3, #0x54]
    w[16] = PUSH_LR
    w[17] = bl(at(17), at(0))
    w[18] = bl(at(18), at(8))
    return struct.pack(f"<{len(w)}I", *w)


def test_the_users_of_the_port_and_of_each_format_set_up_are_found() -> None:
    u = s.spi_users(image())
    assert u.port_ctor == at(0)
    assert u.port_users == [at(16)]
    assert u.formats == {at(8): [at(16)]}
    assert s.format_sites(s.words(image())) == [(at(9), 0x54)]


def test_a_bic_that_stores_elsewhere_is_not_a_format_set_up() -> None:
    w = (BIC_WDELAY, 0xE5832004, 0)
    assert s.format_sites(w) == []


def test_bl_targets_are_signed_and_conditional_calls_are_ignored() -> None:
    assert s.bl_target(bl(at(16), at(0)), at(16)) == at(0)
    assert s.bl_target(0x1B000000, at(0)) is None


def test_an_image_without_spi1_is_an_error() -> None:
    with pytest.raises(ValueError, match="found 0"):
        s.spi_users(bytes(64))


def test_main_prints_addresses(tmp_path, capsys) -> None:
    path = tmp_path / "code.bin"
    path.write_bytes(image())
    assert s.main([str(path)]) == 0
    assert "port constructor 0xc0000000" in capsys.readouterr().out
