import arm_program_fields as apf


def test_patch_writes_each_value_at_its_bits():
    patched = apf.patch(bytes(apf.HEADER + 820))
    word = int.from_bytes(patched[apf.HEADER :], "big")
    for f in apf.FIELDS:
        assert (word >> (820 * 8 - f.bit - f.width)) & ((1 << f.width) - 1) == f.value
    assert patched[: apf.HEADER] == bytes(apf.HEADER)


def test_a_field_recalled_differently_is_reported():
    got = {f.name: [f.value if f.recalled is None else f.recalled] for f in apf.FIELDS}
    assert apf.mismatches(got) == []
    got["bus_organ"] = [0]
    assert apf.mismatches(got) == ["bus_organ: wrote 1, recalled [0]"]
