import lle_wah_probe as wp
import pytest


def test_the_envelope_word_is_c_minus_4_of_each_layer():
    assert wp.envelope_address("A") == 0xC1942
    assert wp.envelope_address("B") == 0xC1968


def test_every_config_probes_both_layers_and_only_bypass_writes_the_gates():
    for config in wp.CONFIGS:
        options = wp.probe_options(config)
        assert "fx1:0xC1942:1" in options and "fx1:0xC1968:1" in options
        assert options.count("--dsp-message") == (4 if config.endswith("-bypass") else 0)


def test_the_environment_switches_rate_and_filter_apart():
    base = {"X": "1"}
    assert wp.probe_env("firmware", base) == base
    assert wp.probe_env("half", base)["NS4_LLE_FX_FW_RATE"] == "0"
    assert "NS4_LLE_IIR_ACCEL" not in wp.probe_env("half", base)
    assert wp.probe_env("firmware-bypass", base)["NS4_LLE_IIR_ACCEL"] == "0"
    assert "NS4_LLE_FX_FW_RATE" not in wp.probe_env("firmware-bypass", base)
    assert base == {"X": "1"}


def test_peaks_are_read_from_the_probe_lines():
    out = (
        "probe fx1:0xc1942+1: peak 0.109350, first non-zero tick 1531\n"
        "probe fx1:0xc1968+1: peak 0.000000, first non-zero tick -\n"
    )
    assert wp.parse_peaks(out) == {"A": 0.10935, "B": 0.0}
    assert wp.parse_peaks("") == {}


def test_an_unknown_program_is_refused(tmp_path):
    (tmp_path / "index.jsonl").write_text('{"slug": "a"}\n')
    with pytest.raises(SystemExit, match="not in"):
        wp.main(["--work", str(tmp_path), "--lle-dir", str(tmp_path), "b"])
