import lle_census_metrics as cm
import lle_switches


def test_only_the_opt_out_values_switch_a_default_off():
    for off in ("0", "false", " Off "):
        assert not lle_switches.switched_on(off), off
    for on in ("1", "true", "on"):
        assert lle_switches.switched_on(on), on


def test_the_census_flags_read_every_opt_out_like_zero():
    row = {"engines": ["synth"], "oracle_limits": ["synth_amp_model"]}
    for off in ("0", "false", "off"):
        assert cm.flags_of(row, f"NS4_LLE_FX_FIR={off}") == "synth_amp_model", off
    assert cm.flags_of(row, "NS4_LLE_FX_FIR=1") == ""
    delay = {"engines": ["synth"], "oracle_limits": ["delay_full_wet"]}
    for off in ("0", "false", "off"):
        assert cm.flags_of(delay, f"NS4_LLE_PRU_DELAY={off}") == "delay_full_wet", off
    assert cm.flags_of(delay, "NS4_LLE_PRU_DELAY=1") == ""
