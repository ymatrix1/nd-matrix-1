import lle_census_variants as v


def row(switch, base, new):
    out = {"switch": switch, "slug": "p"}
    for side, values in (("base", base), ("new", new)):
        out |= {f"{side}_{m}": str(x) for m, x in zip(v.METRICS, values)}
    return out


def test_excess_counts_only_what_is_over_a_limit():
    r = row("s", (6.0, 2.0, 0.0, -20.0), (0.0, 0.0, 0.0, 0.0))
    assert v.excess(r, "base") == 1.0 + 1.0
    assert v.excess(r, "new") == 0.0


def test_summary_ranks_switches_by_the_excess_they_remove():
    rows = [
        row("small", (4.5, 0, 0, 0), (3.0, 0, 0, 0)),
        row("big", (0, 12.0, 0, 0), (0, 4.0, 0, 0)),
        row("big", (0, 0, 0, 0), (6.0, 0, 0, 0)),
    ]
    out = v.summarise(rows)
    assert [o[0] for o in out] == ["big", "small"]
    assert out[0][1:4] == (2, 1, 1)


def test_a_small_move_is_not_a_change():
    base = dict.fromkeys(v.METRICS, 1.0)
    assert not v.moved(base, base | {"level": 1.2})
    assert v.moved(base, base | {"colour": 1.4})


def test_every_switch_is_a_flag_list():
    assert all(flags and isinstance(flags, list) for flags in v.SWITCHES.values())


def test_a_switch_only_renders_the_programs_of_its_engine():
    base = {
        "o": {"row": {"engines": ["organ"]}},
        "s": {"row": {"engines": ["piano", "synth"]}},
    }
    assert list(v.programs_of("b3-tail", base)) == ["o"]
    assert list(v.programs_of("legacy-synth-stage3", base)) == ["s"]
    assert list(v.programs_of("firmware-all", base)) == ["o", "s"]


def test_a_missing_render_is_reported_and_not_scored(tmp_path):
    base = {"hash": b"", "gaps": None}
    r = v.compare_render("s", "p", tmp_path / "none.wav", base)
    assert r == {"switch": "s", "slug": "p", "status": "missing"}
    assert v.summarise([r]) == []


def test_an_identical_render_gives_no_row(tmp_path):
    wav = tmp_path / "a.wav"
    wav.write_bytes(b"x")
    base = {"hash": v.hashlib.sha256(b"x").digest()}
    assert v.compare_render("s", "p", wav, base) is None


def test_a_run_starts_from_an_empty_csv(tmp_path):
    out = tmp_path / "x.csv"
    out.write_text("stale\n")
    v.write_rows(out, [])
    assert out.read_text() == ",".join(v.FIELDS) + "\n"


def test_the_wave_table_baseline_replaces_the_census_hash(tmp_path, monkeypatch):
    (tmp_path / "native").mkdir()
    (tmp_path / "native" / "p.wet.wav").write_bytes(b"new")
    monkeypatch.setattr(v, "render", lambda *a: tmp_path)
    monkeypatch.setattr(v, "gaps", lambda *a: dict.fromkeys(v.METRICS, 0.0))
    base = {
        "p": {
            "name": "p.wet.wav",
            "hash": b"old",
            "oracle": {},
            "median": 0.0,
            "gaps": dict.fromkeys(v.METRICS, 8.0),
        }
    }
    rows = v.rebase(None, base)
    assert [r["switch"] for r in rows] == ["wave-tables"]
    assert base["p"]["hash"] == v.hashlib.sha256(b"new").digest()
    assert base["p"]["gaps"]["level"] == 0.0


def test_the_added_switches_of_the_gap_table_are_known():
    for name in ("synth-unison-sync", "synth-set6", "legacy-piano-fx1", "fx-synth-cab"):
        assert name in v.SWITCHES
