"""Unit tests for tools/lle_full_census.py (synthetic images and a fake oracle, no firmware)."""

from __future__ import annotations

import json
import subprocess
from pathlib import Path

import lle_full_census as fc
import pytest
from test_arm_program_load import blank_image, program


def row(engines: list[str], **extra: object) -> dict:
    base = {"slug": "Bank_A__X", "engines": engines, "fx": "syn1:rvb", "master_compressor": 0.0}
    base.update(reverb_type=3, sample=None, piano=None, piano_layer="A")
    base.update(extra)
    return base


def lle_dir(root: Path) -> Path:
    for chip in ("PNO", "ORG", "FX", "SY", "SMP"):
        (root / chip).mkdir(parents=True)
        for name in (*fc.CHIP_FILES, "core1_l2.bin"):
            (root / chip / name).write_bytes(b"\0")
    (root / "arm").mkdir()
    (root / "arm" / "bank0_CODE.bin").write_bytes(b"\0")
    (root / "arm" / "eeprom.bin").write_bytes(blank_image())
    return root


def test_both_sides_get_the_same_note() -> None:
    cmd = fc.native_command(Path("n"), Path("b"), Path("w"), 2, None)
    assert [cmd[i + 1] for i, a in enumerate(cmd) if a == "--event"] == fc.events()
    args = fc.oracle_config(row(["synth"]), "wet")
    assert args[args.index("--note-on") + 1] == f"{fc.NOTE_ON}:{fc.NOTE}:{fc.VELOCITY}"
    assert args[args.index("--note-off") + 1] == f"{fc.NOTE_OFF}:{fc.NOTE}"
    assert "--only-file" in fc.native_command(Path("n"), Path("b"), Path("w"), 2, Path("f"))


def test_a_piano_only_program_plays_through_the_post_stage() -> None:
    r = row(["piano"], piano="p.npno", piano_layer="B")
    args = fc.oracle_config(r, "wet")
    assert args[args.index("--fx-routing") + 1] == "firmware"
    assert "--smp-bus-tap" not in args and "--smp-gates" not in args
    assert args[args.index("--library-layer") + 1] == "B"
    assert args[args.index("--npno") + 1] == "p.npno"
    assert set(fc.oracle_chips(r)) == {"PNO", "ORG", "FX", "SMP"}
    assert fc.native_variant(r, "wet") == "wet"


def test_the_bus_tap_opt_out_reads_the_layer_bus() -> None:
    r = row(["piano"], piano="p.npno", piano_layer="B", piano_bus_tap=True)
    args = fc.oracle_config(r, "wet")
    assert "--smp-bus-tap" in args and "--fx-routing" not in args
    assert fc.oracle_chips(r) == {"SMP": (1,), "FX": (1, 2)}


def test_the_bus_tap_opt_out_runs_a_mixed_program_without_its_piano() -> None:
    r = row(["piano", "synth", "sample"], piano="p.npno", sample="s.nsmp4", piano_bus_tap=True)
    args = fc.oracle_config(r, "wet")
    assert "--library" not in args and args[args.index("--fx-routing") + 1] == "firmware"
    assert args[args.index("--sample") + 1] == "s.nsmp4"
    assert "SY" in fc.oracle_chips(r)
    assert fc.native_variant(r, "dry") == "dry-np"
    assert "SY" not in fc.oracle_chips(row(["organ"]))


def test_the_dry_run_and_a_program_without_reverb_leave_the_reverb_off() -> None:
    wet = fc.oracle_config(row(["synth"]), "wet")
    assert wet[wet.index("--fx-reverb") + 1] == "3"
    for args in (
        fc.oracle_config(row(["synth"]), "dry"),
        fc.oracle_config(row(["synth"], reverb_type=None), "wet"),
    ):
        assert args[args.index("--fx-reverb") + 1] == "off"


def test_build_world_links_the_chips_and_stores_the_variant_program(tmp_path) -> None:
    images = lle_dir(tmp_path / "lle")
    (tmp_path / "p.ns4p").write_bytes(program(0b010, 0, 0b10))
    r = row(["organ"], program=str(tmp_path / "p.ns4p"), dry_program=str(tmp_path / "p.ns4p"))
    world = tmp_path / "world"
    fc.build_world(world, images, r, "dry")
    assert sorted(p.name for p in world.iterdir()) == ["FX", "ORG", "PNO", "arm"]
    assert (world / "FX" / "core1_l2.bin").is_symlink()
    assert (world / "arm" / "bank0_CODE.bin").is_symlink()
    assert (world / "arm" / "eeprom.bin").read_bytes() != blank_image()


def test_a_run_is_recorded_and_skipped_the_next_time(tmp_path, monkeypatch) -> None:
    images = lle_dir(tmp_path / "lle")
    (tmp_path / "p.ns4p").write_bytes(program(0b010, 0, 0b10))
    r = row(["synth"], program=str(tmp_path / "p.ns4p"), dry_program=str(tmp_path / "p.ns4p"))

    def oracle(cmd, **_):
        Path(cmd[cmd.index("--wav") + 1]).write_bytes(b"")
        return subprocess.CompletedProcess(cmd, 0, "", "")

    monkeypatch.setattr(fc.subprocess, "run", oracle)
    exe = tmp_path / "oracle"
    work = tmp_path / "work"
    assert fc.jobs_of([r, {"error": "x"}], work) == [(r, "wet"), (r, "dry")]
    assert fc.run_oracle(work, images, exe, r, "wet")["rc"] == 0
    assert fc.done(work, r["slug"], "wet")
    assert fc.jobs_of([r], work) == [(r, "dry")]
    assert not (work / "world" / "Bank_A__X.wet").exists()


def test_a_failed_run_keeps_its_message_and_is_retried(tmp_path) -> None:
    r = row(["synth"], program="missing", dry_program="missing")
    result = fc.run_oracle(tmp_path, lle_dir(tmp_path / "lle"), Path("no-such-exe"), r, "wet")
    assert result["rc"] == -1 and result["error"]
    assert not fc.done(tmp_path, r["slug"], "wet")


def test_a_program_without_effects_runs_once(tmp_path) -> None:
    r = row(["synth"], fx="")
    assert fc.has_no_effects(r)
    assert fc.jobs_of([r], tmp_path) == [(r, "wet")]
    assert not fc.has_no_effects(row(["synth"], fx="", master_compressor=2.0))


def test_cli_and_index(tmp_path) -> None:
    (tmp_path / "index.jsonl").write_text(json.dumps({"slug": "a"}) + "\n\n")
    assert fc.load_index(tmp_path) == [{"slug": "a"}]
    ns = fc.parser().parse_args(["run", "--work", "w", "--lle-dir", "l", "--backup", "b"])
    assert ns.jobs == 4 and ns.func is fc.cmd_run


def test_the_oracle_runs_with_the_leslie_accelerator(tmp_path, monkeypatch) -> None:
    images = lle_dir(tmp_path / "lle")
    (tmp_path / "p.ns4p").write_bytes(program(0b010, 0, 0b10))
    r = row(["organ"], program=str(tmp_path / "p.ns4p"), dry_program=str(tmp_path / "p.ns4p"))
    seen = []

    def oracle(cmd, env, **_):
        seen.append((cmd, env))
        return subprocess.CompletedProcess(cmd, 3, "", "failed")

    monkeypatch.setattr(fc.subprocess, "run", oracle)
    exe = tmp_path / "oracle"
    result = fc.run_oracle(tmp_path, images, exe, r, "wet")
    assert result["rc"] == 3 and result["error"] == "failed"
    assert seen[-1][1]["NS4_LLE_FIR_ACCEL"] == "1"
    fc.run_oracle(tmp_path, images, exe, r, "wet", extra=("--extra",))
    assert seen[-1][0][-1] == "--extra"


def test_a_system_without_symlinks_gets_copies(tmp_path, monkeypatch) -> None:
    def refuse(self, target):
        raise OSError(1314, "A required privilege is not held by the client")

    monkeypatch.setattr(Path, "symlink_to", refuse)
    (tmp_path / "source").write_bytes(b"image")
    fc.link_or_copy(tmp_path / "source", tmp_path / "link")
    assert (tmp_path / "link").read_bytes() == b"image"


def test_an_organ_program_gets_the_swell_pedal_up_unless_the_script_moves_it() -> None:
    args = fc.oracle_config(row(["organ"]), "wet")
    assert args[args.index("--cc") + 1] == f"{fc.SWELL_TICK}:4:127"
    assert "--cc" not in fc.oracle_config(row(["synth"]), "wet")
    moved = fc.oracle_config(row(["organ"]), "wet", ["1200:cc:4:64", *fc.events()])
    assert [moved[i + 1] for i, a in enumerate(moved) if a == "--cc"] == ["1200:4:64"]


def test_a_work_directory_belongs_to_one_oracle(tmp_path):
    exe = tmp_path / "lle_engine_run"
    exe.write_bytes(b"one")
    work = tmp_path / "w"
    work.mkdir()
    first = fc.oracle_stamp(tmp_path / "images", exe)
    fc.claim_work(work, first)
    fc.claim_work(work, first)
    exe.write_bytes(b"two")
    with pytest.raises(SystemExit):
        fc.claim_work(work, fc.oracle_stamp(tmp_path / "images", exe))


def test_the_oracle_stamp_names_the_effective_fx_rate(tmp_path, monkeypatch):
    exe = tmp_path / "exe"
    exe.write_bytes(b"x")
    monkeypatch.delenv("NS4_LLE_FX_FW_RATE", raising=False)
    assert "NS4_LLE_FX_FW_RATE=1" in fc.oracle_stamp(tmp_path, exe).splitlines()
    monkeypatch.setenv("NS4_LLE_FX_FW_RATE", "0")
    assert "NS4_LLE_FX_FW_RATE=0" in fc.oracle_stamp(tmp_path, exe).splitlines()


def test_the_oracle_stamp_names_the_fir_as_on_by_default(tmp_path, monkeypatch):
    exe = tmp_path / "exe"
    exe.write_bytes(b"x")
    monkeypatch.delenv("NS4_LLE_FX_FIR", raising=False)
    assert "NS4_LLE_FX_FIR=1" in fc.oracle_stamp(tmp_path, exe).splitlines()
    monkeypatch.setenv("NS4_LLE_FX_FIR", "off")
    assert "NS4_LLE_FX_FIR=off" in fc.oracle_stamp(tmp_path, exe).splitlines()


def test_the_oracle_stamp_names_the_output_filter_only_when_set(tmp_path, monkeypatch):
    exe = tmp_path / "exe"
    exe.write_bytes(b"x")
    monkeypatch.delenv("NS4_LLE_OUTPUT_AA", raising=False)
    assert "NS4_LLE_OUTPUT_AA" not in fc.oracle_stamp(tmp_path, exe)
    monkeypatch.setenv("NS4_LLE_OUTPUT_AA", "1")
    assert "NS4_LLE_OUTPUT_AA=1" in fc.oracle_stamp(tmp_path, exe).splitlines()


def test_the_oracle_stamp_drops_the_pru_path_at_the_half_rate(tmp_path, monkeypatch):
    exe = tmp_path / "exe"
    exe.write_bytes(b"x")
    monkeypatch.delenv("NS4_LLE_PRU_DELAY", raising=False)
    monkeypatch.delenv("NS4_LLE_FX_FW_RATE", raising=False)
    assert "NS4_LLE_PRU_DELAY=1" in fc.oracle_stamp(tmp_path, exe).splitlines()
    for off in ("0", "false", "off"):
        monkeypatch.setenv("NS4_LLE_FX_FW_RATE", off)
        stamp = fc.oracle_stamp(tmp_path, exe)
        assert "NS4_LLE_PRU_DELAY=0" in stamp.splitlines(), off


def test_a_layer_with_its_own_sample_is_bound_to_that_layer() -> None:
    r = row(["sample"], sample="a.nsmp4", layer_samples={"c": "c.nsmp4", "b": "b.nsmp4"})
    args = fc.oracle_config(r, "wet")
    layers = [args[i + 1] for i, a in enumerate(args) if a == "--sample-layer"]
    assert layers == ["b=b.nsmp4", "c=c.nsmp4"]
    assert "--sample-layer" not in fc.oracle_config(row(["sample"], sample="a.nsmp4"), "wet")


def test_a_piano_only_run_is_given_no_pru_path() -> None:
    base = {"NS4_LLE_PRU_DELAY": "1", "X": "y"}
    assert fc.oracle_env({"engines": ["synth"]}, base)["NS4_LLE_PRU_DELAY"] == "1"
    routed = {"engines": ["piano"]}
    assert fc.oracle_env(routed, base)["NS4_LLE_PRU_DELAY"] == "1"
    env = fc.oracle_env({"engines": ["piano"], "piano_bus_tap": True}, base)
    assert "NS4_LLE_PRU_DELAY" not in env and env["X"] == "y" and env["NS4_LLE_FIR_ACCEL"] == "1"


def test_the_piano_bus_tap_flag_marks_every_piano_row(tmp_path) -> None:
    rows = [
        row(["piano", "synth"], slug="m", piano="p.npno", piano_layer="B"),
        row(["piano"], slug="s", piano="p.npno", piano_layer="A"),
        row(["organ"], slug="o"),
    ]
    text = "".join(json.dumps(r) + "\n" for r in rows)
    (tmp_path / "index.jsonl").write_text(text)
    mixed, solo, _ = fc.load_index(tmp_path)
    assert fc.firmware_piano(mixed) and fc.firmware_piano(solo)
    fc.mark_piano_bus_tap(tmp_path)
    mixed, solo, organ = fc.load_index(tmp_path)
    assert not fc.firmware_piano(mixed) and fc.tapped(solo) and not fc.tapped(mixed)
    assert "piano_bus_tap" not in organ
    assert fc.native_variant(mixed, "dry") == "dry-np"


def test_the_bus_tap_flag_is_parsed_and_off_by_default() -> None:
    base = ["run", "--work", "w", "--lle-dir", "d", "--backup", "b"]
    assert not fc.parser().parse_args(base).piano_bus_tap
    assert fc.parser().parse_args([*base, "--piano-bus-tap"]).piano_bus_tap


def test_the_oracle_stamp_records_the_accelerator(monkeypatch, tmp_path) -> None:
    exe = tmp_path / "lle_engine_run"
    exe.write_bytes(b"x")
    monkeypatch.delenv("NS4_LLE_IIR_ACCEL", raising=False)
    assert "NS4_LLE_IIR_ACCEL=1" in fc.oracle_stamp(tmp_path, exe)
    monkeypatch.setenv("NS4_LLE_IIR_ACCEL", "0")
    assert "NS4_LLE_IIR_ACCEL=0" in fc.oracle_stamp(tmp_path, exe)


def test_a_piano_run_reads_the_live_voice_meters(monkeypatch) -> None:
    monkeypatch.delenv("NS4_LLE_LIVE_RETURN", raising=False)
    piano = row(["piano"], piano="p.npno", piano_layer="A")
    for r in (piano, {**piano, "piano_bus_tap": True}):
        assert "--live-return" in fc.oracle_config(r, "wet")
    assert "--live-return" not in fc.oracle_config(row(["synth"]), "wet")
    # the opt-out of the bus tap carries no piano in a mixed program, so nothing to meter
    mixed = row(["piano", "synth"], piano="p.npno", piano_bus_tap=True)
    assert "--live-return" not in fc.oracle_config(mixed, "wet")


def test_the_live_return_has_an_opt_out_that_the_stamp_names(tmp_path, monkeypatch) -> None:
    exe = tmp_path / "exe"
    exe.write_bytes(b"x")
    piano = row(["piano"], piano="p.npno", piano_layer="A")
    monkeypatch.delenv("NS4_LLE_LIVE_RETURN", raising=False)
    assert "NS4_LLE_LIVE_RETURN=1" in fc.oracle_stamp(tmp_path, exe).splitlines()
    monkeypatch.setenv("NS4_LLE_LIVE_RETURN", "0")
    assert "--live-return" not in fc.oracle_config(piano, "wet")
    assert "NS4_LLE_LIVE_RETURN=0" in fc.oracle_stamp(tmp_path, exe).splitlines()


def test_a_two_piano_program_gives_the_oracle_both_files() -> None:
    one = row(["piano"], piano="a.npno", piano_layer="A")
    assert "--library-second" not in fc.oracle_config(one, "wet")
    args = fc.oracle_config({**one, "piano_second": "b.npno"}, "wet")
    for flag, value in (
        ("--library-second", "b.npno"),
        ("--library-layer-second", "B"),
        ("--npno-second", "b.npno"),
    ):
        assert args[args.index(flag) + 1] == value
