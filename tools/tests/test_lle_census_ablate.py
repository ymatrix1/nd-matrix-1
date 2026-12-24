from pathlib import Path

import lle_census_ablate as ab
import pytest


def test_only_synth_only_programs_are_ablated():
    rows = [{"engines": ["synth"]}, {"engines": ["piano", "synth"]}, {"error": "x"}]
    assert ab.synth_programs(rows, (("synth",),)) == [rows[0]]


def test_a_program_the_ablation_does_not_change_is_skipped(tmp_path: Path):
    (tmp_path / "progs").mkdir()
    (tmp_path / "abl").mkdir()
    for name, data in (("same", b"a"), ("diff", b"b")):
        (tmp_path / "progs" / f"{name}.ns4p").write_bytes(b"a")
        (tmp_path / "abl" / f"{name}.ns4p").write_bytes(data)
    rows = [{"program": str(tmp_path / "abl" / f"{n}.ns4p")} for n in ("same", "diff")]
    assert ab.changed(tmp_path, tmp_path / "abl", rows) == [rows[1]]


def test_the_summary_reports_how_much_excess_an_ablation_removes():
    row = {"ablation": "filter", "slug": "p"}
    row |= {f"base_{m}": "0" for m in ab.METRICS} | {"base_colour": "12"}
    row |= {f"abl_{m}": "0" for m in ab.METRICS} | {"abl_colour": "8"}
    line = ab.summarise([row])[-1]
    assert line.startswith("| filter | 1 | 12.0 | 8.0 |")
    assert line.endswith("| 1.0 (50%) |")


def test_a_render_compared_with_itself_has_not_moved(monkeypatch):
    bands = ab.au.np.zeros(len(ab.au.CENTRES))
    sound = {"level": -20.0, "tail": -30.0, "width": -10.0, "bands": bands}
    monkeypatch.setattr(ab.au, "read_wav", lambda path: path)
    monkeypatch.setattr(ab.au, "measure", lambda x: sound)
    assert ab.moved(Path("a"), Path("b")) == 0.0


def test_the_median_of_an_even_group_is_between_its_middle_values():
    rows = []
    for colour in ("8", "12"):
        row = {"ablation": "filter", "slug": colour}
        row |= {f"{s}_{m}": "0" for s in ("base", "abl") for m in ab.METRICS}
        rows.append(row | {"base_colour": colour})
    assert ab.summarise(rows)[-1].startswith("| filter | 2 | 10.0 |")


def test_a_directory_from_another_build_is_emptied(tmp_path: Path):
    out = tmp_path / "filter"
    ab.fresh_dir(out, "a")
    (out / "old.wav").write_bytes(b"x")
    ab.fresh_dir(out, "a")
    assert (out / "old.wav").exists()
    ab.fresh_dir(out, "b")
    assert not (out / "old.wav").exists()


def test_failed_native_rows_are_left_out():
    rows = [{"entry": "a", "error": "boom"}, {"entry": "b", "slug": "b"}]
    assert ab.rendered(rows) == [rows[1]]


def test_a_missing_or_different_baseline_render_is_named(tmp_path: Path):
    rows = [{"slug": s, "engines": ["synth"]} for s in ("same", "diff", "gone")]
    for d in ("work", "out"):
        (tmp_path / d / "native").mkdir(parents=True)
    for slug, data in (("same", b"a"), ("diff", b"b"), ("gone", None)):
        (tmp_path / "work" / "native" / f"{slug}.dry.wav").write_bytes(b"a")
        if data:
            (tmp_path / "out" / "native" / f"{slug}.dry.wav").write_bytes(data)
    assert ab.differing(tmp_path / "work", tmp_path / "out", rows) == ["diff", "gone"]


def test_a_new_oracle_image_changes_the_stamp(tmp_path: Path):
    for name in ("lle_census_native", "lle_engine_run"):
        (tmp_path / name).write_bytes(b"exe")
    image = tmp_path / "lle" / "FX" / "core1_sram.bin"
    image.parent.mkdir(parents=True)
    image.write_bytes(b"one")
    ns = ab.argparse.Namespace(bin=tmp_path, lle_dir=tmp_path / "lle")
    before = ab.stamp(ns)
    image.write_bytes(b"two")
    assert ab.stamp(ns) != before


def test_the_fx_rate_switch_changes_the_stamp(tmp_path: Path, monkeypatch):
    for name in ("lle_census_native", "lle_engine_run"):
        (tmp_path / name).write_bytes(b"exe")
    ns = ab.argparse.Namespace(bin=tmp_path, lle_dir=tmp_path / "lle")
    monkeypatch.delenv("NS4_LLE_FX_FW_RATE", raising=False)
    before = ab.stamp(ns)
    monkeypatch.setenv("NS4_LLE_FX_FW_RATE", "1")
    assert ab.stamp(ns) != before


def test_an_ablation_needs_the_oracle_of_the_census(tmp_path: Path):
    (tmp_path / "lle_engine_run").write_bytes(b"exe")
    ns = ab.argparse.Namespace(work=tmp_path, bin=tmp_path, lle_dir=tmp_path / "images")
    with pytest.raises(SystemExit):
        ab.check_oracle(ns)
    ab.fc.claim_work(tmp_path, ab.fc.oracle_stamp(ns.lle_dir, (tmp_path / "lle_engine_run")))
    ab.check_oracle(ns)
