import zipfile

import ns4_settings as st


def payload(**values):
    table = st.params()
    word, at = 0x42 << (76 * 8 - 8), 8
    for name in st.FIELDS:
        low, high, default, width = table[name]
        raw = values.get(name, default) & ((1 << width) - 1)
        word |= raw << (76 * 8 - at - width)
        at += width
    return word.to_bytes(76, "big")


def test_the_layout_covers_bits_8_to_249():
    values = st.decode(payload(), st.params())
    assert values[0].bit == 8
    assert values[-1].bit + values[-1].width == 249
    assert all(v.value == v.default for v in values)


def settings_bytes(body: bytes) -> bytes:
    header = bytearray(st.HEADER)
    header[:4], header[8:12] = b"CBIN", b"ns4t"
    header[-2:] = st.SCHEMA.to_bytes(2, "big")
    return bytes(header) + body


def test_other_files_are_refused_with_a_message(tmp_path, capsys):
    f = tmp_path / "s.ns4t"
    for data in (b"short", settings_bytes(bytes(76))):
        f.write_bytes(data)
        assert st.main([str(f)]) == 1
        assert str(f) in capsys.readouterr().err
    backup = tmp_path / "b.ns4b"
    with zipfile.ZipFile(backup, "w") as z:
        z.writestr("meta.xml", "<a/>")
    assert st.main([str(backup)]) == 1
    assert "no settings file" in capsys.readouterr().err


def test_negative_values_and_wide_ranges_decode(tmp_path, capsys):
    f = tmp_path / "s.ns4t"
    f.write_bytes(settings_bytes(payload(TransposeGlobal=-6, FineTune=-50, VibATGain=90)))
    got = {v.name: v.value for v in st.decode(st.read_file(f), st.params())}
    assert (got["TransposeGlobal"], got["FineTune"], got["VibATGain"]) == (-6, -50, 90)
    assert st.main([str(f), "--check"]) == 0
    assert "FineTune: -50, default 0" in capsys.readouterr().out
    assert st.main([str(f)]) == 0
