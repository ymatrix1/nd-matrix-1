"""The verdict of `arm_arp_program_change`; the run itself needs the local firmware."""

import arm_arp_program_change as tool
from arm_master_restart import RESTART


def test_no_restart_at_the_change_keeps_the_position():
    assert tool.verdict(1, 0, 100) == "keeps the position"
    assert tool.verdict(1, 1, 100) == "restarts"


def test_a_count_of_zero_means_nothing_without_the_control_and_the_load():
    assert tool.verdict(0, 0, 100) == "unknown"
    assert tool.verdict(1, 0, 0) == "unknown"


def test_the_control_hooks_the_master_restart():
    assert RESTART == 0xC023C690
    assert len(tool.POSITION_WORDS) == 3
