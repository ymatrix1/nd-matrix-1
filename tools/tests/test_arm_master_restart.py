import arm_master_restart as restart


def test_the_first_note_is_counted_from_the_key():
    events = [(100, "note_on"), (340, "note_on"), (500, "note_on")]
    assert restart.first_note_ms(events, 220) == 5.0
    assert restart.first_note_ms(events, 600) is None


def test_the_patch_runs_synth_a_from_the_master_clock():
    assert "A.mst_clk=1" in restart.PATCHES and "A.kb_sync=0" in restart.PATCHES
