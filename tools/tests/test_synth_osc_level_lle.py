import struct

import numpy as np
import synth_osc_level_lle as m


def wav(path, mono):
    data = np.repeat(mono.astype("<f4")[:, None], 2, axis=1).tobytes()
    fmt = struct.pack("<HHIIHH", 3, 2, 43402, 43402 * 8, 8, 32)
    head = b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(data))
    path.write_bytes(b"RIFF" + struct.pack("<I", 4 + len(head) + len(data)) + b"WAVE" + head + data)


def tone(amp, partials=((1, 1.0),), n=m.ca.HELD[1] + 10):
    t = np.arange(n) / m.ca.RATE
    return amp * sum(a * np.sin(2 * np.pi * m.NOTE_HZ * k * t) for k, a in partials)


def test_level_pitch_and_second_harmonic_of_a_tone():
    x = m.held(np.repeat(tone(0.5, ((1, 1.0), (2, 0.1)))[:, None], 2, axis=1))
    assert abs(m.level_db(x) - 10 * np.log10(0.25 * 1.01 / 2)) < 0.01
    assert abs(m.period_hz(x) - m.NOTE_HZ) < 1.0
    assert abs(m.harmonic_db(x, 2.0) + 20.0) < 0.1
    assert m.level_db(np.zeros(0)) == -200.0


def test_offsets_cancel_the_constant_output_gain():
    levels = {
        "ref": {m.EMU: -40.0, "def": -30.0},
        "loud": {m.EMU: -41.0, "def": -23.0},
    }
    off = m.offsets(levels, "ref", ["def"])
    assert off["ref"] == [0.0]
    assert off["loud"] == [8.0]


def test_report_reads_a_run(tmp_path, capsys):
    work = tmp_path / "w"
    for d in ("lle", "native"):
        (work / d).mkdir(parents=True)
    (work / "index.jsonl").write_text('{"slug": "w_0_2_0"}\n{"slug": "w_5_1_0"}\n')
    for slug, lle, native in (("w_0_2_0", 0.1, 0.2), ("w_5_1_0", 0.1, 0.4)):
        wav(work / "lle" / f"{slug}.dry.wav", tone(lle))
        wav(work / "native" / f"{slug}.def.wav", tone(native))
    assert m.main(["report", "--work", str(work), "--open", str(work)]) == 0
    out = capsys.readouterr().out
    assert "w_5_1_0       6.0" in out
    assert "filter    0.0    0.0" in out


def test_a_render_tag_called_lle_keeps_the_emulated_level(tmp_path):
    for d in ("lle", "native"):
        (tmp_path / d).mkdir()
    (tmp_path / "index.jsonl").write_text('{"slug": "a"}\n')
    wav(tmp_path / "lle" / "a.dry.wav", tone(0.1))
    wav(tmp_path / "native" / "a.lle.wav", tone(0.4))
    v = m.levels_of(tmp_path, ["lle"])["a"]
    assert abs(v["lle"] - v[m.EMU] - 12.04) < 0.01


def test_the_measured_window_is_what_the_census_note_leaves():
    n = len(m.held(np.zeros((100_000, 2))))
    assert abs(n / m.ca.RATE - 0.103) < 0.001
