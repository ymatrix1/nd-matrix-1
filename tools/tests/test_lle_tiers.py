"""Tests of the tier flags the oracle tools use."""

import json

import lle_census_tap as tap
import lle_full_census as census
import lle_parity_census as parity
import lle_tiers
import pytest


def test_default_is_the_uop_tier():
    assert lle_tiers.flags({}) == ["--sharc-tier", "uop"]
    assert lle_tiers.flags({lle_tiers.ENV: ""}) == ["--sharc-tier", "uop"]


def test_the_environment_selects_the_interpreter():
    assert lle_tiers.flags({lle_tiers.ENV: "interp"}) == ["--sharc-tier", "interp"]


def test_golden_commands_carry_the_tier(monkeypatch, tmp_path):
    monkeypatch.delenv(lle_tiers.ENV, raising=False)
    cmd = parity.golden_command("lle_golden", tmp_path, "pno-key", 10, tmp_path / "wav_x")
    assert cmd[-2:] == ["--sharc-tier", "uop"]


def test_a_done_marker_of_another_tier_is_not_current(monkeypatch, tmp_path):
    mark = tmp_path / "done"
    monkeypatch.delenv(lle_tiers.ENV, raising=False)
    assert not lle_tiers.marker_current(mark)
    mark.write_text(lle_tiers.done_text())
    assert lle_tiers.marker_current(mark)
    assert tap.job_done(tmp_path, "plain")
    monkeypatch.setenv(lle_tiers.ENV, "interp")
    assert not lle_tiers.marker_current(mark)
    assert not tap.job_done(tmp_path, "plain")
    # a marker without a tier was rendered by the interpreter
    mark.write_text("ok\n")
    assert lle_tiers.marker_current(mark)


def test_a_per_job_marker_of_another_tier_does_not_finish_the_job(monkeypatch, tmp_path):
    monkeypatch.delenv(lle_tiers.ENV, raising=False)
    for tag in ("plain", "tap"):
        (tmp_path / f"done_{tag}").write_text(lle_tiers.done_text())
        assert tap.job_done(tmp_path, tag)
    monkeypatch.setenv(lle_tiers.ENV, "interp")
    assert not tap.job_done(tmp_path, "plain")
    assert not tap.job_done(tmp_path, "tap")


def test_the_census_does_not_hand_uop_renders_to_an_interp_resume(monkeypatch, tmp_path):
    exe = tmp_path / "lle_engine_run"
    exe.write_bytes(b"x")
    monkeypatch.delenv(lle_tiers.ENV, raising=False)
    census.claim_work(tmp_path, census.oracle_stamp(tmp_path, exe))
    wav, status = census.paths(tmp_path, "p", "wet")
    wav.parent.mkdir(parents=True)
    wav.write_bytes(b"w")
    status.write_text(json.dumps({"rc": 0, "sharc_tier": "uop"}))
    assert census.done(tmp_path, "p", "wet")
    monkeypatch.setenv(lle_tiers.ENV, "interp")
    assert not census.done(tmp_path, "p", "wet")
    with pytest.raises(SystemExit):
        census.claim_work(tmp_path, census.oracle_stamp(tmp_path, exe))


def test_interpreter_renders_serve_any_tier(monkeypatch):
    monkeypatch.delenv(lle_tiers.ENV, raising=False)
    assert lle_tiers.record_current({})
    assert lle_tiers.record_current({"sharc_tier": "interp"})
    assert lle_tiers.record_current({"sharc_tier": "uop"})
    monkeypatch.setenv(lle_tiers.ENV, "interp")
    assert lle_tiers.record_current({})
    assert not lle_tiers.record_current({"sharc_tier": "uop"})
