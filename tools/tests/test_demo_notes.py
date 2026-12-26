import demo_notes as dn
import numpy as np

RATE = 48000


def saw(midi: float, seconds: float) -> np.ndarray:
    t = np.arange(int(seconds * RATE)) / RATE
    f = 440.0 * 2 ** ((midi - 69) / 12)
    return sum(np.sin(2 * np.pi * f * k * t) / k for k in range(1, 9)) * 0.3


def test_midi_of_maps_a440_and_silence():
    assert dn.midi_of(np.array([440.0, 220.0, 0.0])).tolist() == [69.0, 57.0, 0.0]


def test_tracker_finds_two_notes_and_their_times():
    x = np.concatenate([saw(45, 0.4), np.zeros(RATE // 10), saw(52, 0.4)])
    notes = dn.segment(*dn.yin(x, RATE))
    assert [n["midi"] for n in notes] == [45, 52]
    assert abs(notes[1]["onset_s"] - 0.5) < 0.04
    assert abs(notes[0]["offset_s"] - 0.4) < 0.06


def test_tracker_splits_a_legato_pitch_change():
    notes = dn.segment(*dn.yin(np.concatenate([saw(60, 0.3), saw(62, 0.3)]), RATE))
    assert [n["midi"] for n in notes] == [60, 62]


def test_chords_read_both_notes_and_hold_the_shared_one():
    a = saw(48, 1.0) + saw(55, 1.0)
    b = saw(50, 1.0) + saw(55, 1.0)
    notes = dn.chords(np.concatenate([a, b]), RATE, [(0.0, 1.0), (1.0, 2.0)])
    got = {(n["midi"], n["onset_s"], n["offset_s"]) for n in notes}
    assert got == {(48, 0.0, 1.0), (55, 0.0, 2.0), (50, 1.0, 2.0)}


def test_chord_keys_drops_harmonics_and_detuned_sidebands():
    found = [(48.0, 0.0), (48.5, -6.0), (60.0, -8.0), (67.0, -11.0), (64.0, -3.0)]
    assert dn.chord_keys(found) == [48, 64]


def test_transpose_drops_keys_out_of_range():
    notes = [{"midi": 5}, {"midi": 60}]
    assert [n["midi"] for n in dn.transpose(notes, -12)] == [48]


def test_legato_extends_only_across_short_gaps_between_different_keys():
    notes = [
        {"midi": 60, "onset_s": 0.0, "offset_s": 0.99},
        {"midi": 62, "onset_s": 1.0, "offset_s": 1.5},
        {"midi": 64, "onset_s": 2.0, "offset_s": 2.5},
    ]
    out = dn.legato(notes)
    assert out[0]["offset_s"] == 1.01
    assert out[1]["offset_s"] == 1.5


def test_window_clips_notes_and_carries_the_pedal():
    doc = {
        "events": [{"midi": 60, "onset_s": 0.5, "offset_s": 3.0}],
        "pedal": [{"t": 0.2, "value": 127}, {"t": 2.5, "value": 0}],
    }
    out = dn.window(doc, 1.0, 2.0)
    assert out["events"] == [{"midi": 60, "onset_s": 0.0, "offset_s": 1.0}]
    assert out["pedal"] == [{"t": 0.0, "value": 127}]


def test_tick_script_releases_before_it_strikes_again():
    doc = {
        "events": [
            {"midi": 60, "onset_s": 0.0, "offset_s": 0.5, "velocity": 80},
            {"midi": 60, "onset_s": 0.5, "offset_s": 1.0, "velocity": 80},
        ],
        "pedal": [{"t": 0.25, "value": 127}],
    }
    assert dn.tick_script(doc, 100, 1000) == [
        "100:on:60:80",
        "350:cc:64:127",
        "600:off:60",
        "600:on:60:80",
        "1100:off:60",
    ]


def test_fold_pedal_holds_notes_until_the_pedal_comes_up():
    doc = {
        "events": [
            {"midi": 60, "onset_s": 0.0, "offset_s": 0.5},
            {"midi": 64, "onset_s": 0.2, "offset_s": 0.4},
            {"midi": 60, "onset_s": 1.0, "offset_s": 1.2},
        ],
        "pedal": [{"t": 0.1, "value": 127}, {"t": 2.0, "value": 0}],
    }
    out = dn.fold_pedal(doc)
    assert [n["offset_s"] for n in out["events"]] == [1.0, 2.0, 2.0]
    assert out["pedal"] == []


def test_spread_moves_events_off_a_shared_tick():
    assert dn.spread(["5:on:60:90", "5:on:64:90", "9:off:60"], 24) == [
        "5:on:60:90",
        "29:on:64:90",
        "9:off:60",
    ]


def test_pitch_trace_follows_a_glide_from_the_onset(tmp_path):
    x = np.concatenate([np.zeros(RATE // 2), saw(43, 0.5), saw(48, 1.0)])
    assert abs(dn.onset_time(x, RATE) - 0.5) < 0.02
    got = dn.pitch_trace(x, RATE, [0.2, 1.0, 5.0], 34, 49)
    assert abs(got[0] - 43) < 0.1 and abs(got[1] - 48) < 0.1
    assert np.isnan(got[2])


def test_trace_command_writes_one_row_per_source_and_time(tmp_path):
    import struct

    data = (saw(48, 1.0) * 30000).astype("<i2").tobytes()
    fmt = struct.pack("<HHIIHH", 1, 1, RATE, RATE * 2, 2, 16)
    body = b"WAVEfmt " + struct.pack("<I", 16) + fmt + b"data" + struct.pack("<I", len(data))
    (tmp_path / "a.wav").write_bytes(b"RIFF" + struct.pack("<I", len(body + data)) + body + data)
    out = tmp_path / "t.csv"
    args = ["trace", str(out), f"a={tmp_path / 'a.wav'}", "--times", "0.2,0.5"]
    assert dn.main([*args, "--lo", "34", "--hi", "60"]) == 0
    head, *rows = out.read_text().splitlines()
    assert head == "source,time_s,midi"
    assert [r.rsplit(",", 1)[0] for r in rows] == ["a,0.2", "a,0.5"]
    assert all(abs(float(r.rsplit(",", 1)[1]) - 48) < 0.05 for r in rows)
