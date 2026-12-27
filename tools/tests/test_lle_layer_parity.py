"""`tools/lle_layer_parity.py` on synthetic WAVs (no firmware)."""

import json
import struct

import lle_layer_parity as p
import numpy as np


def write_wav(path, x, rate=8000):
    data = np.repeat(np.asarray(x, "<f4")[:, None], 2, axis=1).tobytes()
    fmt = struct.pack("<HHIIHH", 3, 2, rate, rate * 8, 8, 32)
    body = b"WAVEfmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", len(data))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"RIFF" + struct.pack("<I", len(body) + len(data)) + body + data)


def test_the_held_window_starts_30_ms_after_note_on_and_ends_at_note_off():
    x = np.arange(16000)
    w = p.held(x, 8000.0, 2400, 24000)
    assert (w[0], w[-1]) == (1040, 7999)


def test_a_gap_at_the_setup_offset_has_no_residual(tmp_path):
    t = np.arange(8000)
    x = 0.1 * np.sin(t * 0.3) * (1 + (t // 800) % 2)
    write_wav(tmp_path / "n.wav", x * 10 ** (p.OFFSET_DB["synth"] / 20))
    write_wav(tmp_path / "l.wav", x)
    got = p.part_levels(tmp_path / "n.wav", tmp_path / "l.wav", "synth", 0, 24000)
    assert abs(got["residual_db"]) < 1e-4
    assert abs(got["gap_db"] - 10.55) < 1e-4
    assert got["envelope_corr"] > 0.999


def test_the_mix_puts_each_setup_on_the_native_scale():
    one = np.ones((2, 4), dtype=np.float32)
    got = p.mix([(one, "synth"), (one, "piano")])
    assert np.allclose(got, 10 ** (10.55 / 20) + 10 ** (8.5 / 20))


def test_a_flat_or_short_envelope_has_no_correlation():
    assert p.correlation(np.ones(4), np.arange(4.0)) is None
    assert p.correlation(np.ones(1), np.ones(1)) is None
    assert p.envelope(np.zeros((2, 10)), 8000.0).size == 0
    assert p.db(0.0) == float("-inf")


def test_a_late_envelope_is_found_at_its_lag():
    a = np.tile(np.r_[np.ones(5), np.zeros(35)], 5)
    got = p.aligned(a, np.r_[np.zeros(7), a])
    assert got["lag_ms"] == 70
    assert got["envelope_corr"] > 0.999
    assert p.aligned(np.ones(4), np.ones(4)) == {"envelope_corr": None, "lag_ms": None}


def test_two_equal_uncorrelated_parts_are_3_db_louder():
    assert abs(p.power_sum([-20.0, -20.0]) - (-16.99)) < 0.01


def test_report_compares_each_part_and_the_mix(tmp_path):
    rows = []
    parts = [("all", ["piano", "synth"]), ("syn_a", ["synth"]), ("piano", ["piano"])]
    for tag, engines in parts:
        slug = f"X__{tag}"
        rows.append(
            {"slug": slug, "engines": engines, "piano": "p.npno", "fx": "", "piano_bus_tap": True}
        )
        t = np.arange(8000)
        x = 0.1 * np.sin(t * 0.2)
        scale = 10 ** (p.OFFSET_DB["piano" if tag == "piano" else "synth"] / 20)
        for variant in ["wet", "dry"]:
            write_wav(tmp_path / "lle" / f"{slug}.{variant}.wav", x)
            write_wav(tmp_path / "native" / f"{slug}.{variant}.wav", x * scale)
            write_wav(tmp_path / "native" / f"{slug}.{variant}-np.wav", x * scale)
    (tmp_path / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
    got = p.report(tmp_path, 0, 24000)
    assert abs(got["parts"]["all.wet"]["residual_db"]) < 1e-4
    assert abs(got["parts"]["piano.dry"]["residual_db"]) < 1e-4
    assert abs(got["additivity.wet"]["lle_db"]) < 1e-4
    # the mix of the two LLE parts is louder than either native file alone
    assert got["together.wet"]["residual_db"] < 0


def test_a_firmware_routed_piano_part_counts_in_the_sum_and_is_not_mixed_again(tmp_path):
    rows = []
    for tag, engines in [("all", ["piano", "synth"]), ("syn_a", ["synth"]), ("piano", ["piano"])]:
        slug = f"X__{tag}"
        rows.append({"slug": slug, "engines": engines})
        x = 0.1 * np.sin(np.arange(8000) * 0.2)
        for variant in ["wet", "dry"]:
            write_wav(tmp_path / "lle" / f"{slug}.{variant}.wav", x)
            write_wav(tmp_path / "native" / f"{slug}.{variant}.wav", x)
    (tmp_path / "index.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
    got = p.report(tmp_path, 0, 24000)
    assert "together.wet" not in got
    # two solo parts of equal level: their power sum is 3 dB over the one file given as "all"
    assert abs(got["additivity.dry"]["lle_db"] + 3.0103) < 1e-3
