import synth_fm_phases as p


def test_wave_word_is_the_strip_scale():
    assert p.wave_word(0, 0) == 0x8000
    assert p.wave_word(0, 3) == 3 << 16
    assert p.wave_word(1, 0) == 0


def test_records_are_flags_then_offsets_per_voice_of_three_cores():
    words = {}
    for i, (chip, core) in enumerate(p.CORES):
        for op in range(4):
            words[chip, core, p.FLAGS_AT + 4 * op] = op & 1
            for v in range(p.VOICES):
                words[chip, core, p.OFFSETS_AT + p.VOICE_STRIDE * v + op] = i << 24 | v << 8 | op
    out = p.records(words)
    assert len(out) == 48
    assert out[0][:4] == bytes([0, 1, 0, 1])
    assert int.from_bytes(out[17][4 + 8 : 4 + 12], "little") == 1 << 24 | 1 << 8 | 2


def test_fingerprint_is_fnv1a_and_chains():
    assert p.fingerprint([b""]) == p.FNV_SEED
    assert p.fingerprint([b"a"]) == 0xAF63DC4C8601EC8C
    assert p.fingerprint([b"b"], p.fingerprint([b"a"])) == p.fingerprint([b"ab"])
