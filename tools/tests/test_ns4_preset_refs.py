import zipfile

import ns4_preset_refs as refs


def program(at: int, value: int) -> bytes:
    payload = int.to_bytes(value << (820 * 8 - at - 32), 820, "big")
    return bytes(refs.HEADER) + payload


def test_name_hash_matches_the_rust_values():
    assert refs.name_hash("Grand") == 793138669
    assert refs.name_hash("Grand") != refs.name_hash("grand")


def test_a_stored_hash_that_names_a_preset_is_counted(tmp_path, capsys):
    backup = tmp_path / "b.ns4b"
    with zipfile.ZipFile(backup, "w") as z:
        z.writestr("Program/a.ns4p", program(180, refs.name_hash("Pad")))
        z.writestr("Program/b.ns4p", program(180, 12345))
        z.writestr("Synth Preset/Pad.ns4y", b"x")
    assert refs.main([str(backup)]) == 0
    assert "synth A: 1 of 2 hashes" in capsys.readouterr().out
